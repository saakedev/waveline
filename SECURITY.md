# Security

Please report a weakness privately, with [a security advisory](https://github.com/saakedev/waveline/security/advisories/new), not in a public issue. Say what you did, what happened and which version you used.

The newest release is the one that gets fixes.

**What Waveline can reach:** the page runs in the browser and has no server of its own. The Windows app hears what the computer plays and reads which song is on; both stay on the computer. It reads no files other than the ones you open. Twice a day it asks GitHub whether there is a newer version, downloads that and compares its SHA-256. It moves in when you close Waveline, open it or have left it alone for a while, never during a song, and you can switch this off. When you let it colour your keyboard, it talks to Razer Synapse or OpenRGB on the same computer.
