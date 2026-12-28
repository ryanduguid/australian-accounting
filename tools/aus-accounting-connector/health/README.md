# Hosted connector health

A separate Worker checks the public connector every 5 minutes. Each check sends
an older protocol `ping` and a current `describe_tax_worksheet` request for GST.
Each must return HTTP 200 and the expected result within 8 seconds. The monitor
accepts up to 64 KiB per decoded response. The requests use synthetic inputs,
follow no redirects and need no credentials.

Two failed checks in successive 5-minute intervals trigger one email. A single
failure or a gap in the schedule does not start an incident. The first healthy
check after an incident triggers one recovery email. A private SQLite Durable
Object stores the latest interval, failure count and notification state. It
does not store addresses, requests or responses. The monitor saves each
incident and recovery as a separate record with its original check time.
It retries rejected notices in order, sending up to 2 incident or recovery emails
per tick. The monitor waits up to 4 seconds for each send. A delayed
acceptance after that timeout or an interruption before the acceptance is
saved can cause a duplicate.

The monitor also warns at 30 and 7 days before 00:00 UTC on 31 March 2027
(Payday Super) and 30 June 2027 (the hosted connector). A missed tick catches
up in the current warning window. Each warning retries independently, even if
an incident email or an earlier warning failed. The check time and days
remaining refer to the first attempt. The monitor drops unsent warnings
when the stop date changes or passes, even if a scheduled check runs late.
Update the dates and their tests whenever a review extends either deadline.

## Before enabling the timer

1. Verify the recipient with Cloudflare and confirm an approved sender on the
   sending domain. Keep both addresses out of source control and logs.
2. In the connector directory, install the locked dependencies with `npm ci`.
   Check the account and the separate Worker name
   `aus-accounting-connector-health` in `health/wrangler.toml`. Run
   `npx wrangler deploy --config health/wrangler.toml --dry-run`.
3. Set the required secrets `ALERT_TO` and `ALERT_FROM` privately on the monitor.
   Use the secret prompts, never command arguments containing addresses. Verify
   both bindings before enabling the cron schedule. The connector deployment
   does not deploy this Worker.
4. Deploy the monitor with `npx wrangler deploy --config health/wrangler.toml`.
   Confirm successful scheduled events and no public route. Test incident and
   recovery handling locally with synthetic mail.

[Mail to verified recipients](https://developers.cloudflare.com/email-service/platform/pricing/)
is free. The monitor and its [Durable Object](https://developers.cloudflare.com/durable-objects/platform/pricing/)
use account resources. An account limit can stop both the connector and the
monitor.

## Daily fallback

GitHub Actions runs the same probe from outside Cloudflare at 22:17 UTC daily.
Enable failed workflow notifications for **Daily connector health** and check
that scheduled runs continue. A manual run on main checks the same endpoint.
This job needs no Cloudflare secrets and can fail independently of the timer.
