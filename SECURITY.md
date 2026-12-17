# Security policy

## Supported versions

WhereDidISave is in development. Security fixes will be prioritized on the current `main` branch and applicable supported releases once published. Review the [Releases page](https://github.com/mandaldhruv/WhereDidISave/releases) for available versions.

## Reporting a vulnerability

Please use a private reporting channel for security-sensitive findings. Visit the repository's [Security advisories page](https://github.com/mandaldhruv/WhereDidISave/security/advisories) and choose **Report a vulnerability** if private vulnerability reporting is enabled. Otherwise contact [Dhruv Mandal](https://github.com/mandaldhruv) through the contact details available on his profile to arrange a private channel.

Include the following information where possible.

- Affected version, platform and operating system version.
- Expected and observed behavior, impact and the smallest reproducible example.
- Relevant code paths, stack traces or logs with personal information removed.
- Whether disclosure has already occurred and any suggested remediation.

Use synthetic files and paths in reproductions. Avoid attaching private documents, credentials, local databases or sensitive reports. Please coordinate public disclosure with the maintainer so a fix can be prepared. The project does not currently promise a formal response-time SLA or bounty.

## Scope

Examples of relevant issues include path traversal, unintended overwrite or data loss, unsafe symlink/reparse-point handling, incorrect move journal recovery, unauthorized folder access, destructive undo and exposure of sensitive local metadata.

Routine bugs and feature ideas belong in the [issue tracker](https://github.com/mandaldhruv/WhereDidISave/issues).
