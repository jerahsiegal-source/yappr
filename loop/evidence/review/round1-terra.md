# Round 1, GPT-6.1 Terra (medium), on a1472d0
VERDICT: CHANGES · SCORE: 5/10

- F1 [blocker] acceptance-matrix.md:3: all ten Done items are still pending (final paired speed and RAM runs, 90-minute meeting, clean Windows install, live Google sign-in, final-build journeys, Windows CI, owner voice preference). The change to pause and stop is not measured. The matrix reports these limits honestly. Fix: complete them on the final build.
- F2 [blocker] parity-inventory.md:24: some pass rows cite evidence that does not establish the row. P010 (in-memory and network privacy) cites a capture-failure unit test; P026 (restart then repaste) cites a same-session journey; P427 (audio never leaves the machine) cites a local HTTP stand-in instead of a network capture; P452 cites a key journey without the release-to-paste range. 438 passes overstates the evidence. Fix: regrade unsupported rows, audit the rest against their own wording.
- F3 [blocker] progress.md:31: the matched voice samples are kept outside the branch. Fix: durable, indexed access to the audio and its build identities with the evidence.
- F4 [blocker] progress.md:69: a history scan opened blobs from other experiment branches before it was stopped; no output was read. Fix: keep the disclosure in the final report and keep scans restricted.

Read-only review. More than 25 inventory rows sampled; other passing rows were not independently verified.
