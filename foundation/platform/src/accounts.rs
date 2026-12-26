//! The people and groups of this computer, by the numbers that files carry (PRP-03).

use std::collections::BTreeMap;

use onyx_core::{GroupId, UserId};

#[cfg(unix)]
mod unix;

/// Who there is, and who we are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
    users: BTreeMap<UserId, String>,
    groups: BTreeMap<GroupId, String>,
    /// Who runs Onyx. `None` where files have no owner with a number.
    me: Option<UserId>,
    /// The groups that `me` belongs to.
    mine: Vec<GroupId>,
}

impl Accounts {
    /// For tests, and for a system where all of it is known already.
    #[must_use]
    pub fn new(
        users: impl IntoIterator<Item = (UserId, String)>,
        groups: impl IntoIterator<Item = (GroupId, String)>,
        me: UserId,
        mine: Vec<GroupId>,
    ) -> Self {
        Self {
            users: users.into_iter().collect(),
            groups: groups.into_iter().collect(),
            me: Some(me),
            mine,
        }
    }

    /// Asks the system. The numbers are those that need a name: a large network does not
    /// list everybody, but answers when asked for one.
    #[must_use]
    pub fn read(users: &[UserId], groups: &[GroupId]) -> Self {
        #[cfg(unix)]
        return unix::read(users, groups);
        #[cfg(not(unix))]
        {
            let _ = (users, groups);
            Self::default()
        }
    }

    /// The name of a user, or the number of one who is unknown here.
    #[must_use]
    pub fn user(&self, id: UserId) -> String {
        let name = self.users.get(&id);
        name.cloned().unwrap_or_else(|| id.0.to_string())
    }

    /// The name of a group, or its number.
    #[must_use]
    pub fn group(&self, id: GroupId) -> String {
        let name = self.groups.get(&id);
        name.cloned().unwrap_or_else(|| id.0.to_string())
    }

    /// Whether we may change the permissions of files of this user.
    #[must_use]
    pub fn may_change(&self, owner: UserId) -> bool {
        self.is_administrator() || self.me == Some(owner)
    }

    /// Whom a file can be given to. Only an administrator can give any away.
    #[must_use]
    pub fn new_users(&self) -> Vec<(UserId, String)> {
        let all = self.users.iter().filter(|_| self.is_administrator());
        let mut all: Vec<_> = all.map(|(id, name)| (*id, name.clone())).collect();
        all.sort_by(|one, other| one.1.cmp(&other.1));
        all
    }

    /// Which groups a file of ours can go to: our own, or any for an administrator.
    #[must_use]
    pub fn new_groups(&self) -> Vec<(GroupId, String)> {
        let mut all: Vec<_> = if self.is_administrator() {
            let all = self.groups.iter();
            all.map(|(id, name)| (*id, name.clone())).collect()
        } else {
            let mine = self.mine.iter();
            mine.map(|id| (*id, self.group(*id))).collect()
        };
        all.sort_by(|one, other| one.1.cmp(&other.1));
        all.dedup();
        all
    }

    fn is_administrator(&self) -> bool {
        self.me == Some(UserId(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accounts(me: u32) -> Accounts {
        let users = [(UserId(0), "root".into()), (UserId(7), "ada".into())];
        let groups = [(GroupId(0), "root".into()), (GroupId(7), "ada".into())];
        Accounts::new(users, groups, UserId(me), vec![GroupId(7), GroupId(99)])
    }

    #[test]
    fn people_have_names_or_at_least_numbers() {
        let accounts = accounts(7);
        assert_eq!(accounts.user(UserId(7)), "ada");
        assert_eq!(accounts.user(UserId(8)), "8");
        assert_eq!(accounts.group(GroupId(99)), "99");
    }

    #[test]
    fn only_an_administrator_changes_what_belongs_to_others() {
        let ada = accounts(7);
        assert!(ada.may_change(UserId(7)) && !ada.may_change(UserId(0)));
        assert_eq!(ada.new_users().len(), 0);
        let groups: Vec<_> = ada.new_groups().into_iter().map(|(id, _)| id.0).collect();
        assert_eq!(groups, [99, 7]);

        let root = accounts(0);
        assert!(root.may_change(UserId(7)));
        assert_eq!((root.new_users().len(), root.new_groups().len()), (2, 2));
        assert!(!Accounts::default().may_change(UserId(0)));
    }
}
