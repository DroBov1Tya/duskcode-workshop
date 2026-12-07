# openai

OpenAI's models for duskcode, as two provider kinds:

- **ChatGPT**: sign in with your ChatGPT plan in the browser; no API key. Requests run
  on the plan, and the provider shows how much of its five-hour and weekly windows is
  used.
- **OpenAI API**: a key from platform.openai.com. duskcode keeps the key and sends it
  itself; this program is not started for it.

duskcode makes every model request itself. This program runs the ChatGPT sign-in and,
per call, hands duskcode the request headers (renewing the tokens when they are about to
end), the plan's models and its usage. The sign-in record is kept by duskcode in the
system keychain, as a provider's key is, and handed to the program on each call; the
program keeps nothing itself.

It may connect to `https://auth.openai.com` (the sign-in) and `https://api.openai.com`
(the models and usage) only, through duskcode's broker.
