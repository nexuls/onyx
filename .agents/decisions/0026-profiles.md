# 0026: Pictures of authors from the site of the repository

- **Status:** Accepted
- **Date:** 2026-12-30

## Context

The user wants the profile and the picture of authors and committers, from GitHub or GitLab, depending on where `origin` is, wherever Onyx shows somebody from git. A commit has only a name and an address.

## Decision

- **Only the site of the repository is asked,** and only `github.com` and `gitlab.com`. An address in the settings of a repository can be anything, so no other server is contacted.
- **GitHub** tells the accounts of a whole page of commits at once. People who are not on it are looked for by one of their commits, at most 25 for each repository, since it answers 60 questions an hour without a login. After that the address alone brings a picture.
- **GitLab** does not say which account a commit belongs to. It has a picture for an address, which can lie at Gravatar.
- **Nothing of the user is sent:** no token and no login, as in [0016](0016-curl.md). The sites hear the addresses in commits, which they have already if the commits were pushed, and the IP address.
- **It is on at first,** since the user asked for the pictures everywhere. "Show pictures of authors" in the settings for Git switches it off.
- **Pictures are not trusted.** Only the helper process opens them ([0013](0013-decoding-process.md)).
- **Kept in the cache:** 7 days, or 1 day if nobody was found, so that a start does not ask everything again.
- **A letter stands there** until the picture comes, and where there is none.

## Consequences

- Opening the history of a repository on these sites now goes to the network. The documents for users say so.
- Commits that were not pushed can have addresses the site did not know.
- Private repositories mostly have only pictures, and those only for public addresses.
- Somebody with two names in the commits is two people, also with the same account. A `.mailmap` in the repository joins them, as for git.

## Alternatives

- **The token of the user, or `gh`:** more answers, also for private repositories, but Onyx would touch passwords for the sake of pictures.
- **Gravatar for everything:** another company hears about every address, and few people have a picture there.
- **Asking first:** a question about pictures at every first repository is more in the way than a switch.
