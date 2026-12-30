# iSender's own pictures

These can change without a new version of Simple Shell. iSender looks at `community.json` when it starts and every six hours.

1. Put the new picture in this folder, for example `face-2.png`. It should be square, at least 512 by 512.
2. In `community.json`, name the file and its SHA-256 fingerprint:

```json
"pictures": {
  "profile": { "file": "face-2.png", "sha256": "…64 letters and digits…" },
  "welcome": { "file": "welcome-2.png", "sha256": "…" }
}
```

`profile` is the face of the iSender account in the community. `welcome` greets people before they sign in. Take an entry out and the built-in picture is back. A file whose fingerprint doesn't match isn't shown. Needs Simple Shell 0.75 or newer.
