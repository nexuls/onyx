//! Asks a site that is only a table here. No test may reach the web.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use onyx_testkit::{Repo, Tree};

use super::*;
use crate::Git;

const PICTURES: &str = "https://avatars.githubusercontent.com/";
const SHA: &str = "1111111111111111111111111111111111111111";

struct Table {
    repo: Repo,
    cache: Tree,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Table {
    fn at(address: &str) -> Self {
        let repo = Repo::new();
        repo.git(&["remote", "add", "origin", address]);
        Self {
            repo,
            cache: Tree::new(&[]),
            asked: Arc::default(),
        }
    }

    fn open(&self, answers: &[(&str, &str)]) -> (Profiles, Receiver<Told>) {
        let git = Git::find()
            .unwrap()
            .with_users_settings(self.repo.settings());
        let repository = Repository::around(&self.repo.path(), &git, &Control::default());
        let answers: HashMap<_, _> = answers
            .iter()
            .map(|(address, answer)| ((*address).to_owned(), answer.as_bytes().to_vec()))
            .collect();
        let asked = Arc::clone(&self.asked);
        let load: Load = Arc::new(move |address, _| {
            asked.lock().unwrap().push(address.to_owned());
            answers.get(address).cloned().ok_or(Miss::Refused)
        });
        let (sender, told) = channel();
        let cache = AbsPath::parse(self.cache.at("")).unwrap();
        let repository = repository.unwrap().unwrap();
        let profiles = Profiles::with(load, repository, Some(&cache), move |answer| {
            let _ = sender.send(answer);
        });
        (profiles, told)
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
}

fn ask(profiles: &Profiles, told: &Receiver<Told>, email: &str) -> Option<Profile> {
    profiles.ask(Who {
        email: email.into(),
        commit: Some(CommitId::parse(SHA).unwrap()),
    });
    match told.recv_timeout(Duration::from_secs(10)).unwrap() {
        Told::Profile(of, profile) => {
            assert_eq!(&*of, email);
            profile
        }
        Told::About(..) => panic!("that was not asked"),
    }
}

fn seen(profile: Option<Profile>) -> (Option<String>, Option<String>) {
    let profile = profile.unwrap();
    let picture = profile.picture;
    (
        profile.account.map(|account| account.login().to_owned()),
        picture.map(|picture| String::from_utf8(picture.to_vec()).unwrap()),
    )
}

fn pair(login: &str, picture: &str) -> (Option<String>, Option<String>) {
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    (some(login), some(picture))
}

#[test]
fn one_page_of_commits_tells_many_accounts() {
    let site = Table::at("https://github.com/ada/sums");
    let commit = |login: &str, email: &str| {
        format!(
            r#"{{"commit": {{"author": {{"email": "{email}"}}}},
            "author": {{"login": "{login}", "avatar_url": "{PICTURES}{login}?v=4"}}}}"#
        )
    };
    let api = "https://api.github.com/repos/ada/sums/commits";
    let page = format!(
        "[{},{}]",
        commit("ada", "Ada@a.invalid"),
        commit("../x", "x@a.invalid")
    );
    let by = |email: &str| format!("{PICTURES}u/e?email={email}&s=160");
    let table = [
        (format!("{api}?per_page=100"), page),
        (format!("{api}/{SHA}"), commit("grace", "grace@a.invalid")),
        (format!("{PICTURES}ada?v=4&s=160"), "of ada".to_owned()),
        (format!("{PICTURES}grace?v=4&s=160"), "of grace".to_owned()),
        (format!("{PICTURES}u/12?s=160"), "of linus".to_owned()),
        (by("nobody%40example%2Einvalid"), "of nobody".to_owned()),
        (by("x%40a%2Einvalid"), "of nobody".to_owned()),
        (by("y%40a%2Einvalid"), "of y".to_owned()),
    ];
    let table: Vec<_> = table
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (profiles, told) = site.open(&table);
    let ask = |email| seen(ask(&profiles, &told, email));
    assert_eq!(ask("ada@a.invalid"), pair("ada", "of ada"));
    assert_eq!(ask("grace@a.invalid"), pair("grace", "of grace"));
    assert_eq!(
        ask("12+linus@users.noreply.github.com"),
        pair("linus", "of linus")
    );
    assert_eq!(ask("x@a.invalid"), pair("", ""));
    assert_eq!(ask("y@a.invalid"), pair("", "of y"));
    let pages = site
        .asked()
        .iter()
        .filter(|asked| asked.contains("per_page"))
        .count();
    assert_eq!(pages, 1);

    // Another start asks for nothing that is known.
    let (profiles, told) = site.open(&[]);
    let again = seen(super::tests::ask(&profiles, &told, "ada@a.invalid"));
    assert_eq!((again, site.asked()), (pair("ada", "of ada"), Vec::new()));
}

#[test]
fn unknown_servers_are_never_asked() {
    let site = Table::at("https://git.example.invalid/ada/sums");
    let (profiles, told) = site.open(&[]);
    assert_eq!(
        ask(&profiles, &told, "12+linus@users.noreply.github.com"),
        None
    );
    assert_eq!(site.asked(), Vec::<String>::new());
}

#[test]
fn people_tell_about_themselves() {
    let site = Table::at("https://gitlab.com/ada/sums");
    let answer = r#"[{"name": "Ada\nL.", "bio": "", "followers": 3}]"#;
    let (profiles, told) = site.open(&[("https://gitlab.com/api/v4/users?username=ada", answer)]);
    let account = Account::parse(Site::GitLab, "ada").unwrap();
    profiles.ask_about(account.clone());
    let Told::About(of, Some(about)) = told.recv_timeout(Duration::from_secs(10)).unwrap() else {
        panic!("no answer");
    };
    assert_eq!((of, about.name.as_deref()), (account, Some("Ada L.")));
    assert_eq!((about.bio, about.followers), (None, Some(3)));
}

#[test]
fn an_account_cannot_lead_elsewhere() {
    for login in ["", "../x", "a/b", "a?b", "-x", "é", "[bot]"] {
        assert_eq!(Account::parse(Site::GitHub, login), None, "{login}");
    }
    let page = |login| Account::parse(Site::GitHub, login).unwrap().page();
    assert_eq!(page("ada"), "https://github.com/ada");
    assert_eq!(page("helper[bot]"), "https://github.com/apps/helper");
}
