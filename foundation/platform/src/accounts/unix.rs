//! Reads `/etc/passwd` and `/etc/group`, and asks a program for whoever is not in them.

use std::process::{Command, Stdio};

use onyx_core::{GroupId, UserId};

use super::Accounts;

pub(super) fn read(users: &[UserId], groups: &[GroupId]) -> Accounts {
    let me = UserId(rustix::process::geteuid().as_raw());
    let mut mine: Vec<_> = rustix::process::getgroups().unwrap_or_default();
    mine.push(rustix::process::getegid());
    let mine: Vec<_> = mine.iter().map(|id| GroupId(id.as_raw())).collect();

    let mut accounts = Accounts::new(
        lines("/etc/passwd").map(|(id, name)| (UserId(id), name)),
        lines("/etc/group").map(|(id, name)| (GroupId(id), name)),
        me,
        mine,
    );
    for id in users {
        if !accounts.users.contains_key(id)
            && let Some(name) = ask("passwd", id.0)
        {
            accounts.users.insert(*id, name);
        }
    }
    let wanted: Vec<_> = groups.iter().chain(&accounts.mine).copied().collect();
    for id in wanted {
        if !accounts.groups.contains_key(&id)
            && let Some(name) = ask("group", id.0)
        {
            accounts.groups.insert(id, name);
        }
    }
    accounts
}

/// Both files begin with the name, and have the number in the third place.
fn lines(file: &str) -> impl Iterator<Item = (u32, String)> {
    let text = std::fs::read(file).unwrap_or_default();
    parse(&String::from_utf8_lossy(&text)).into_iter()
}

fn parse(text: &str) -> Vec<(u32, String)> {
    let parse = |line: &str| {
        let mut fields = line.split(':');
        let name = fields.next().filter(|name| !name.is_empty())?;
        Some((fields.nth(1)?.parse().ok()?, name.to_owned()))
    };
    text.lines().filter_map(parse).collect()
}

/// Accounts can also come from a network or from the system itself. This program knows
/// all sources. macOS has none like it, and then the number is shown.
fn ask(list: &str, id: u32) -> Option<String> {
    let mut command = Command::new("getent");
    command.args([list, &id.to_string()]).stderr(Stdio::null());
    let answer = command.stdin(Stdio::null()).output().ok()?;
    let answer = parse(&String::from_utf8_lossy(&answer.stdout));
    let found = answer.into_iter().find(|(other, _)| *other == id)?;
    Some(found.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_the_system_are_understood() {
        let text = "root:x:0:0::/root:/bin/bash\n# no\nada:x:1000:1000:Ada:/home/ada:/bin/sh\n+\n";
        assert_eq!(parse(text), [(0, "root".into()), (1000, "ada".into())]);
    }

    #[test]
    fn whoever_runs_this_may_change_their_own_files() {
        let accounts = read(&[], &[]);
        let me = accounts.me.unwrap();
        assert!(accounts.may_change(me));
        assert_ne!(accounts.new_groups().len(), 0);
    }
}
