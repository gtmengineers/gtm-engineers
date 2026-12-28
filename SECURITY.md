# Security policy

## Report a security problem

Please tell us privately. Don't open a public issue.

- Use **Report a vulnerability** in this repository's Security tab, or
- email **hello@gtmengineers.si** with "Security" in the subject.

Tell us what you found, the steps to repeat it, the app version, and what someone could do with it. Leave out real keys,
passwords and other people's data.

**What happens next**

1. We reply within 3 working days.
2. We tell you whether we can repeat it and what we plan to do.
3. We fix confirmed problems in a new signed version, and credit you if you'd like.

Please give us a fair chance to release a fix before you write about it. There is no paid bug bounty.

## Testing in good faith

We won't take legal action over research that follows this policy: test only your own copy and your own accounts, don't
read or change other people's data, don't disrupt a service, and stop and tell us if you come across private data.
This covers our software. We can't give permission for other companies' services.

## Supported versions

The latest release gets security fixes. The Mac app updates itself, and checks each update's signature before installing.

## What this covers

**Covered:** the Mac app, the server, and the other code in this repository.

**Not covered:** AI providers, data providers and tools you connect; problems that need someone to already control your
computer; and servers set up with leaked keys, weak passwords or an open database.

## How your data is protected

| | |
|---|---|
| **Where it is** | In a database on your computer, or on your own server. We don't keep a copy. |
| **Keys and sign-ins** | Encrypted in the database (AES-256-GCM). On a Mac, the key that opens them is in the Keychain. |
| **Backups** | Encrypted with a backup code that only you have. |
| **Network** | The Mac app listens only on your own computer. If you turn on a public address for landing pages or forms, it runs through your own Cloudflare account. |
| **Approvals** | Sending, publishing and spending wait for a person by default. You can give a plan a monthly spending amount, or let the Meta media buyer pause ads by itself. Both are off until you turn them on. |
| **Usage counts** | Official downloads send anonymous counts: app version, operating system and how often each part is used. Never names, text, prompts, keys or addresses. Turn them off in the menu or with `DO_NOT_TRACK=1`. |

## What leaves your computer

- **Your AI provider** gets the text needed to answer you or write a draft.
- **Data providers** get the query for a lookup, such as a company name or a keyword.
- **Tools you connect** get what you approve, such as an email or a post.

## Known risk: text that tries to trick an agent

Websites, emails and files can hide instructions meant to steer an AI. Approvals are the main protection: read what an
agent wants to send, publish or buy before you say yes. Be careful with tools you add yourself, since agents use a
tool's read-only actions without asking.

## Checking a download

Each release lists SHA-256 checksums, a parts list (SBOM) and GitHub's signed build record:

```bash
gh attestation verify <file> -R gtmengineers/gtm-engineers
```
