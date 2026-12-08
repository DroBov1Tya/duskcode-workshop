# nanogpt

NanoGPT for duskcode: the **NanoGPT** provider kind, with your API key, and the account's
balance and subscription limits.

## What it shows

- **Balance**: the account's balance in US dollars, to the cent, where duskcode shows a
  provider's balance (the provider settings, the terminal's `/model`, the model menu).
- **Subscription limits**: for a NanoGPT subscription, each limit that is set, such as the
  daily and weekly input tokens and the daily images: how much is used ("250k of 1M
  tokens") and when it resets, beside the balance and in the limits card. A counter
  NanoGPT marks as degraded is left out rather than shown empty; a key without an active
  subscription shows the balance alone.

Both are read when duskcode checks the provider, as when the provider settings or the
terminal's `/model` show it, never on a timer of their own and never after each turn.

## How the key is used

duskcode makes every model request itself, with the key, to
`https://nano-gpt.com/api/v1` (OpenAI-compatible). This program is started only to read
the account. It never sees the key: duskcode lends it to the plugin's broker for that one
call, and the broker puts it into the two requests below, to the provider's own address
only. The program sends nothing else and keeps nothing.

## Endpoints

On the origin of the provider's address (`https://nano-gpt.com`, or
`https://api.nano-gpt.com` for a provider saved with that address):

- `POST /api/check-balance` with the key in `x-api-key`: `usd_balance`
  ([docs](https://docs.nano-gpt.com/api-reference/endpoint/check-balance)).
- `GET /api/subscription/v1/usage` with the key as a bearer token: `active`, `state`,
  `limits` and a counter per limit with `used`, `percentUsed` and `resetAt`
  ([docs](https://docs.nano-gpt.com/api-reference/endpoint/subscription-usage)).

The counters of a token-based trial (`tokens`, `tokenLimits.total`) are not read yet.

## A NanoGPT provider saved before

duskcode read NanoGPT's balance and limits itself before this plugin. A provider saved
then keeps working, with its key and models, as an OpenAI-compatible one. Once this
plugin is on, a provider whose address is on `https://nano-gpt.com` gets its balance and
limits back without connecting again. One on `https://api.nano-gpt.com` does once it is
connected again with the NanoGPT kind.

Needs a duskcode that speaks protocol 59 or later (the provider contract's `account`).
