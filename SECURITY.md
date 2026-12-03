# Security

Cervello is a safety tool, so reports of ways around its limits are welcome and taken seriously.

## Status

No version has been released yet. The code in this repository is an early slice and must not be relied on to protect a real machine.

## How to report a problem

Please report it in private first, so a fix can be ready before the details are public.

1. Open the Security tab of this repository on GitHub.
2. Choose Report a vulnerability.
3. Describe what you did, what you expected and what happened, with the smallest example that shows it.

Please do not open a public issue for a security problem.

## What counts

- A way for an agent to write to git, deploy, send, pay or submit.
- A way to read a secret that the safety floor should hide.
- A way to loosen the safety floor without the admin password.
- A way for a connector tool to run above its tier.
- A way for content from outside, such as a web page or a repository, to be followed as an instruction.

## What to expect

A first answer within a week, an honest assessment and credit in the release notes if you want it.
