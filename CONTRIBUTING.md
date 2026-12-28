# Contributing

Thanks for helping. Small, focused fixes are the easiest for us to review and merge.

## Report a bug or suggest something

[Open an issue](../../issues/new/choose). Look for an existing one first. For a security problem, follow
[SECURITY.md](./SECURITY.md) instead.

Leave out keys, passwords, customer names and email addresses. Check your screenshots for them too.

## Change the code

1. For anything bigger than a small fix, open an issue first so we can agree on it before you spend time.
2. Set up with the [developer guide](./docs/development.md).
3. Keep each pull request to one change. Add a test that fails without it.
4. Run the checks for what you changed: [docs/testing.md](./docs/testing.md).
5. In the pull request, say what changes for the person using the app. Add before and after pictures for screen changes.

## House rules

- **Plain words on screen.** The people using this are marketers. Buttons say what happens, such as "Approve and send".
- **Ask before anything goes out.** New ways to send, publish or spend must wait for a person's yes.
- **Never invent data.** If a lookup finds nothing, say so.
- **Test with made-up companies.** Never put real customer data in code, tests or pictures.
- **Database changes are new files.** Add a numbered file in `migrations/`. Never edit one that has shipped.

By contributing, you agree that your work is released under this project's license: [AGPL-3.0](./LICENSE) with its
[additional terms](./ADDITIONAL-TERMS.md).
