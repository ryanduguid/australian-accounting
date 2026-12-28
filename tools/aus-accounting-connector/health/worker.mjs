// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import { healthy } from './check.mjs';

const INTERVAL = 5 * 60 * 1000;
const STOPS = [
  ['Payday Super deadline check', '2027-03-31'],
  ['Hosted accounting connector', '2027-06-30'],
];

export default {
  async scheduled(controller, env) {
    const monitor = env.MONITOR.getByName('production');
    const response = await monitor.fetch('https://monitor.invalid/', {
      method: 'POST',
      body: JSON.stringify({ time: controller.scheduledTime, ok: await healthy() }),
    });
    if (response.status === 503) throw new Error('Connector notification failed');
    if (!response.ok) throw new Error('Could not record connector health');
  },
};

// Only the timer has a binding to this object. Serialise deliveries as well as
// writes so a delayed or repeated tick cannot advance the streak or send twice.
export class Monitor {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
  }

  async fetch(request) {
    const { time, ok } = await request.json();
    const slot = Math.floor(time / INTERVAL);
    const delivered = await this.ctx.blockConcurrencyWhile(async () => {
      const storage = this.ctx.storage;
      const state = await storage.get('health') ?? {
        slot: -1, failures: 0, outage: false, warnings: new Map(),
      };
      if (slot < state.slot) return true;
      if (slot > state.slot) {
        state.failures = ok ? 0 : slot === state.slot + 1 ? Math.min(state.failures + 1, 2) : 1;
        state.slot = slot;
        const updates = { health: state };
        const outage = !ok && (state.outage || state.failures === 2);
        if (outage !== state.outage) {
          state.outage = outage;
          updates['notice/' + new Date(time).toISOString()] = { recovered: ok, time };
        }
        for (const [name, date] of STOPS) {
          const days = Math.ceil((Date.parse(date) - time) / 86_400_000);
          if (days < 1 || days > 30) continue;
          const key = date + (days <= 7 ? '/7' : '/30');
          if (!state.warnings.has(key)) state.warnings.set(key, { name, date, days, time });
        }
        // Commit the incident transition and its notice together.
        await storage.put(updates);
      }
      // Throwing from this callback resets the object and can lose an accepted send.
      return this.notify(state);
    });
    return new Response(null, { status: delivered ? 204 : 503 });
  }

  async notify(state) {
    let failed = false;
    // Catch up in order without holding the object for an unbounded batch.
    const notices = await this.ctx.storage.list({ prefix: 'notice/', limit: 2 });
    for (const [key, { recovered, time }] of notices) {
      const sent = recovered
        ? await this.send('Connector recovered', 'Ping and the GST description both passed.', time)
        : await this.send('Connector check failed twice', 'Check the public endpoint and Worker limits.', time);
      if (!sent) {
        failed = true;
        break;
      }
      await this.ctx.storage.delete(key);
    }
    // An undelivered incident or earlier warning must not mask a deadline.
    for (const [key, warning] of state.warnings) {
      if (!warning) continue;
      const { name, date, days, time } = warning;
      const current = Math.max(state.slot * INTERVAL, Date.now()) < Date.parse(date)
        && STOPS.some(([service, stop]) => service === name && stop === date);
      if (!current) {
        state.warnings.delete(key);
      } else if (await this.send(name + ' stops on ' + date,
        `Days remaining when checked: ${days}. Review the data and release a refresh before 00:00 UTC on ${date}.`, time)) {
        state.warnings.set(key, null);
      } else {
        failed = true;
        continue;
      }
      await this.ctx.storage.put({ health: state });
    }
    return !failed;
  }

  async send(subject, text, time) {
    try {
      const delivery = this.env.ALERT.send({
        from: this.env.ALERT_FROM, to: this.env.ALERT_TO, subject,
        text: text + '\nChecked at ' + new Date(time).toISOString(),
      });
      // At most 2 incident notices and 4 warnings share the 30-second lock.
      let timer;
      const timeout = new Promise(resolve => { timer = setTimeout(() => resolve(false), 4_000); });
      return await Promise.race([delivery.then(() => true), timeout]).finally(() => clearTimeout(timer));
    } catch {
      // Do not propagate provider errors. They can contain private addresses.
      return false;
    }
  }
}
