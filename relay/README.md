# The relay of iSender

iSender, the messenger of Simple Shell, sends every message through several relays at once. This is ours. It runs on
Cloudflare's free plan (a Worker with one Durable Object), and other relays work beside it.

- It only ever gets closed envelopes. Nobody can read messages here, not even whoever runs it.
- Envelopes don't say who sent them, and it writes down no addresses.
- Envelopes stay for 60 days, so people who were away still get them. After that they are deleted.
- It only takes the few kinds of things iSender needs, checks every signature, and doesn't list anybody's envelopes unless
  asked for one person's.

To run your own: `npm install`, then `npx wrangler deploy`, or connect the repository in Cloudflare under Workers and
choose `relay` as the root directory.
