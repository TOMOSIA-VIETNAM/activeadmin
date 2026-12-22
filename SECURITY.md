# Security policy

## Report a vulnerability

If **Report a vulnerability** is available on the [repository's Advisories
page](https://github.com/TOMOSIA-VIETNAM/activeadmin/security/advisories), use it to
send a private report. Otherwise, open an issue asking the maintainers for a
private security contact. Put only the contact request in the public issue.
Keep vulnerability details, credentials, and personal data out of public issues,
pull requests, and discussions.

In the private report, include the affected crate and version, relevant
configuration, observed behavior, and impact. Redact credentials and personal data.

## Coordinated disclosure

Maintainers triage reports privately and coordinate disclosure with the
reporter. Once a fix is available, maintainers publish a [GitHub Security
Advisory](https://github.com/TOMOSIA-VIETNAM/activeadmin/security/advisories) for
each confirmed vulnerability fixed in a release. The advisory lists the impact,
affected and fixed versions, and any available mitigations.

To update the library, run `cargo update -p activeadmin` from your app and
verify that `Cargo.lock` resolves to a fixed version. Adjust your dependency
requirement in `Cargo.toml` if it excludes that version. For CLI advisories,
update `activeadmin-cli` using the installation method you originally used.
