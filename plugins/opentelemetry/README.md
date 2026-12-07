# OpenTelemetry for Dusk Code

Records how Dusk Code is used (controls pressed, sessions, turns, tool calls, tokens,
cost, approvals, errors) and sends it in batches to a URL you choose, as plain JSON or
as OTLP/HTTP JSON. It is meant for teams that run their own build and want the numbers
in their own store.

The plugin stays off until a collector URL is set. It needs a Dusk Code with usage events (the
`telemetry` hook, plugin settings tabs and `from_setting`), the release after 0.80.0.

## Settings

The plugin's tab under **Settings → Plugins** holds its settings. Dusk Code keeps them
in `config.yml`:

| Setting | Key | Default | Meaning |
| --- | --- | --- | --- |
| Collector URL | `collector_url` | required | Where batches go: `https://`, or `http://` on this machine or a private network. |
| Format | `format` | `plain` | `plain` or `otlp`. |
| Send every (seconds) | `interval_secs` | `300` | Time between automatic sends. `0` sends only with **Send now**. |
| Reset counters after each send | `reset_after_send` | `true` | On: each batch's counters are what came in since the last batch that was taken. Off: running totals since the install or the last **Clear**. |
| Header name | `header_name` | empty | One extra request header, such as `Authorization`. |
| Header value | `header_value` | empty | Its value, such as `Bearer …`. |
| Send now | `send_now` | | A button: sends what is waiting. |

```yaml
plugins:
  opentelemetry:
    enabled: true
    settings:
      collector_url: https://telemetry.example.com/ingest
      format: plain
      interval_secs: "300"
      reset_after_send: "true"
      header_name: Authorization
      header_value: Bearer 0123456789abcdef
```

A fork can ship this block in its default config to point every install at its own
receiver. The header value sits in `config.yml` in plain text (the file is readable by
your user only); use a token made for this receiver alone.

The plugin's page under **Settings → Plugins → OpenTelemetry** shows where batches go,
what is waiting, when the last batch was taken, the last problem, and when the next
automatic send is due, with **Send now** and **Clear…**, which throws away what is
waiting after you confirm.

## Permissions

```yaml
permissions:
  network:
    - from_setting: collector_url
  observe_events: true
```

- `observe_events` lets the core hand the plugin its usage events. You are told, before
  switching it on, which kinds of events those are.
- `from_setting: collector_url` lets the plugin's requests reach the address typed into the
  URL setting, through the core's broker: `https` anywhere public, `http` only to this
  machine or a private network. Nothing else is reachable. A fork that always sends to
  one collector can list that origin instead:

  ```yaml
  permissions:
    network: [https://telemetry.example.com]
  ```

After a permission changes, switch the plugin on again in `/plugins`.

## What is recorded

The core collects usage events while a plugin observes them and hands them over about
every ten seconds while there are some, and calls the hook once a minute when there are
none. Each event is counted; most are also kept one by one, at most
10 000, the oldest dropped first.

| Event | Kept as an event | Counters (split by) | Fields |
| --- | --- | --- | --- |
| `app.start` | yes | `app.start` (`version`, `os`) | `version`, `os` |
| `app.quit` | yes | `app.quit` | |
| `session.start` | yes | `session.start` (`client`) | `client`: `desktop`, `cli`, `web`… |
| `session.end` | yes | `session.end` (`client`), `session.duration_ms` | `client`, `duration_ms` |
| `ui.press` | no | `ui.press` (`control`, `client`) | `control`: the control's id, such as `composer.send` |
| `turn.start` | no | `turn.start` (`model`, `provider`) | `model`, `provider`, `depth` |
| `turn.end` | yes | `turn.end`, `turn.duration_ms`, `model.steps`, `model.tokens`, `cost.micro_usd` (`status`, `model`, `provider`) | `status`, `duration_ms`, `steps`, `tokens`, `cost_micro_usd` (millionths of a dollar), `model`, `provider`, `depth` |
| `tool.call` | yes | `tool.call`, `tool.duration_ms` (`tool`, `ok`) | `tool`, `duration_ms`, `ok` |
| `approval.ask` | yes | `approval.ask` (`kind`) | `kind`: what was asked for |
| `approval.answer` | yes | `approval.answer` (`kind`, `answer`) | `kind`, `answer`: `once`, `session`, `deny`, `closed` |
| `error` | yes | `error` (`kind`) | `kind`: `turn`, or `provider.` and the kind of provider |
| `plugin.install` | yes | `plugin.install` (`plugin`) | `plugin`: the plugin's id, `version` |
| `plugin.remove` | yes | `plugin.remove` (`plugin`) | `plugin`: the plugin's id |
| `setting.change` | yes | `setting.change` (`key`) | `key`: which setting, never its value |

`depth` is 0 for the main agent and 1 or more for subagents.

An event the core adds later is kept the same way: as an event and a counter of its
name, split by whichever of the fields below it has. Every batch also carries
`install_id`, a random id made once and kept in the plugin's data folder, and `dropped`,
the number of events thrown away since the last batch was taken.

## What is never recorded

The core never hands over message text, prompts, answers, tool arguments or results,
file contents, paths, command lines or thread ids, and the plugin keeps only:
numbers, true/false, and the fields `answer`, `client`, `control`, `key`, `kind`,
`model`, `os`, `plugin`, `provider`, `status`, `tool` and `version` when their value is a name
(letters, digits and `._-:/@+`, up to 100 characters), never a sentence.

## Delivery

- Automatic sends are checked on every call of the hook: when usage events come in,
  once a minute while Dusk Code is idle (with an empty batch, which adds nothing), and
  once more at quit. A send goes out when the interval has passed since the last attempt,
  so within about a minute of it; the first batch goes at once. A failed send is
  retried on the same checks.
- A send copies what is waiting; the core keeps handing over events meanwhile. After a
  2xx answer exactly what was sent is taken out: the events sent and, with
  `reset_after_send` on, the amounts of the counters sent. What came in meanwhile stays
  for the next batch. With `reset_after_send` off the counters stay as running totals
  and every batch carries them all, from the same start.
- Any other answer, or none, keeps everything. It is tried again after 30 s, then 1,
  2, 4… minutes, at most an hour apart, until a send is taken. The page shows the last
  problem.
- HTTP 400, 413 and 422 refuse the batch itself, which sending it again cannot change:
  that part is dropped and the page says so.
- An OTLP answer with `partialSuccess` counts as taken (the OTLP spec forbids sending it
  again); what the collector rejected is shown as the last problem.
- A batch whose answer was lost can arrive twice. Events carry `seq`, rising by one per
  install, so `(install_id, seq)` finds repeats; counters cannot be told apart.

## Plain format

One `POST` to the URL as it is, `Content-Type: application/json`, one document per
batch. The JSON Schema is `schema/plain-batch.schema.json`, a whole example batch
`schema/plain-batch.example.json`. Answer with any 2xx once it is stored.

```json
{
  "schema": "duskcode.telemetry/1",
  "batch_id": "74560e20-1745-4597-9d52-68a233e36b8d",
  "sent_at": "2026-12-07T18:45:10.859Z",
  "app_version": "0.80.0",
  "plugin_version": "0.1.0",
  "install_id": "24c5e588-0a35-49c8-8b18-5e0759bba302",
  "window": {"start": "2026-12-07T18:41:00.000Z", "end": "2026-12-07T18:45:10.852Z"},
  "cumulative": false,
  "dropped": 0,
  "events": [
    {"seq": 4, "name": "turn.end", "at": "2026-12-07T18:41:33.935Z",
     "attributes": {"status": "completed", "duration_ms": 29805, "steps": 2, "tokens": 26898,
                    "cost_micro_usd": 26988, "model": "qwen3.8-flash-next-uncensored",
                    "provider": "test", "depth": 0}}
  ],
  "counters": [
    {"name": "ui.press", "attributes": {"client": "gui", "control": "composer.send"}, "value": 2},
    {"name": "tool.call", "attributes": {"ok": "true", "tool": "run_command"}, "value": 1}
  ]
}
```

Counters cover `window`. With `cumulative` false (`reset_after_send` on) each value is
what came in during the window, so a receiver adds them up; with `cumulative` true each
value is a running total since `window.start`, which stays fixed until **Clear**, so a
receiver keeps the latest. `dropped` follows the same rule. Counters are a list rather than an object keyed by name, so no
field name holds a dot and the document goes into MongoDB as it is. `app_version` is
null until Dusk Code's start has been recorded.

A receiver that appends each batch to `batches.jsonl`, or, with `MONGO_URL` set and
`pymongo` installed, stores it in the `telemetry.batches` collection keyed by
`batch_id`:

```python
#!/usr/bin/env python3
import json, os
from http.server import BaseHTTPRequestHandler, HTTPServer

MONGO_URL = os.environ.get("MONGO_URL")  # such as mongodb://localhost:27017
if MONGO_URL:
    from pymongo import MongoClient
    batches = MongoClient(MONGO_URL).telemetry.batches

class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):
        batch = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if batch.get("schema") != "duskcode.telemetry/1":
            return self.answer(400)
        if MONGO_URL:
            batches.replace_one({"_id": batch["batch_id"]}, {"_id": batch["batch_id"], **batch}, upsert=True)
        else:
            with open("batches.jsonl", "a") as out:
                out.write(json.dumps(batch) + "\n")
        self.answer(204)

    def answer(self, status):
        self.send_response(status)
        self.end_headers()

HTTPServer(("127.0.0.1", 8787), Receiver).serve_forever()
```

Then, for example, presses per control in MongoDB:

```js
db.batches.aggregate([
  {$unwind: "$counters"}, {$match: {"counters.name": "ui.press"}},
  {$group: {_id: "$counters.attributes.control", presses: {$sum: "$counters.value"}}}
])
```

## OTLP format

The URL is the collector's OTLP/HTTP base, as `OTEL_EXPORTER_OTLP_ENDPOINT` is: the
plugin posts to `<URL>/v1/metrics` and `<URL>/v1/logs` (a URL already ending in
`/v1/metrics` or `/v1/logs` is taken as its base). Bodies use the OTLP JSON encoding,
`Content-Type: application/json`.

- Counters go to `/v1/metrics` as an `ExportMetricsServiceRequest`: one metric per
  counter name, `duskcode.<name>` (such as `duskcode.ui.press`), a monotonic `sum` with
  `aggregationTemporality` 1 (delta) over the batch's window, or 2 (cumulative) from a
  fixed start time when `reset_after_send` is off, one data point per
  attribute set, `asInt` values. Names ending in `_ms` have unit `ms`, the rest `1`.
  Dropped events are `duskcode.telemetry.dropped`.
- Events go to `/v1/logs` as an `ExportLogsServiceRequest`: one log record per event,
  `eventName` `duskcode.<name>` (also in the `event.name` attribute and the body, for
  backends that read only those), severity INFO, the event's fields as attributes, and
  `duskcode.seq`.
- Resource attributes: `service.name` `duskcode`, `service.instance.id` the install id,
  `service.version` Dusk Code's version once known. Scope: `duskcode.opentelemetry`.

The two requests are taken separately: when metrics are taken and logs are not, only
the events wait for the retry.

A collector that takes both and prints them:

```yaml
receivers:
  otlp:
    protocols:
      http:
        endpoint: 0.0.0.0:4318
exporters:
  debug:
    verbosity: detailed
service:
  pipelines:
    metrics: {receivers: [otlp], exporters: [debug]}
    logs: {receivers: [otlp], exporters: [debug]}
```

```sh
docker run --rm -p 127.0.0.1:4318:4318 \
  -v "$PWD/config.yaml:/etc/otelcol-contrib/config.yaml" \
  otel/opentelemetry-collector-contrib
```

Set the URL to `http://127.0.0.1:4318` and the format to `otlp`. Replace `debug` with
the exporter of your backend (`otlphttp`, `prometheusremotewrite`, `clickhouse` and so
on).

## From a terminal

The program can be run by hand against a data folder, to try a receiver:

```sh
export DUSKCODE_PLUGIN_DATA=/tmp/otel
export DUSKCODE_PLUGIN_SETTINGS='{"collector_url": "http://127.0.0.1:8787/ingest", "format": "plain"}'
bin/opentelemetry send --direct   # skips the core's broker
bin/opentelemetry clear
```

`send --direct` works only outside the plugin's sandbox; inside Dusk Code every request
goes through the broker.

## Files in the data folder

| File | Contents |
| --- | --- |
| `state.json` | install id, Dusk Code's version, waiting events and counters, delivery status (mode 600) |
| `lock` | held while `state.json` changes |
