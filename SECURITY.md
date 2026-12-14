# Security policy

## Reporting a vulnerability

If you believe you've found a security issue in Gesto, please report it
**privately** through this repository's Security Advisory channel, not in
a public issue: the repository's **Security** tab, **"Report a
vulnerability"** (`./security/advisories/new` from the repository's root).
An issue of the gosidian plugin goes to
[gosidian-plugins](https://github.com/daniele-chiappa/gosidian-plugins/security/advisories/new),
one of gosidian itself to
[gosidian's](https://github.com/daniele-chiappa/gosidian/security/advisories/new).

Include a description and the impact you foresee, the steps to reproduce
it, the version (`gesto version`), and how you'd like to be credited. We
acknowledge new advisories within **72 hours** and follow gosidian's
[policy](https://github.com/daniele-chiappa/gosidian/blob/main/SECURITY.md)
for triage, fixes and disclosure.

## Supported versions

The latest release.

## Scope

In scope: the `gesto` command and its image (how it reads an exercise, a
body and its build, how it renders), the viewer (what it loads, what it
keeps in the browser, the photo wizard's handling of photos), and the
pinned downloads of the build.

Out of scope: the browsers, GPU drivers and Mesa that run it, and the
infrastructure around it.
