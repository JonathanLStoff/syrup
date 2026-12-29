---
created: 2026-12-29
updated: 2026-12-29
type: task
status: open
priority: normal
epic: platforms-cli-ci
related: ['@syrup-website']
labels: [docs]
---

# Make a launch video of SYRUP with the /brag skill

## Goal

Run the `/brag` skill on this repository as part of the marketing of SYRUP. The owner asked for this on 2026-12-29: "add a ticket to run a /brag skill on this repos as part of marketing."

## Facts

- No `/brag` skill is installed on the owner's Mac (looked on 2026-12-29).
- The best match found is [latent-spaces/brag](https://github.com/latent-spaces/brag). Its listings say that it reads a project's code and makes a launch video of 15 to 25 seconds with music, a poster picture and text for posts. It draws the video with Hyperframes. This comes from a web search; nobody has read or run the skill yet.
- Installing it means downloading files from the internet, so the owner has to agree first.
- `syrup-website` holds the reviewed design: colours, type and the 3D plugin.
- Section 2 of `LICENSE` limits what others may do with this code. The video and its text must not claim that SYRUP is open source without limits.
- Most of the recent work, such as the vocoder and the iPhone app, is not on GitHub yet.

## Scope

- Read the skill's files before the first run, then install it.
- Make the video, the poster and the text for posts from real screens and real sound of the examples.
- Show the results to the owner. Nothing is posted without the owner's yes.

## Design questions

❓ **Q1** - **Which skill**: is `latent-spaces/brag` the one you mean, and may it be installed?

➡️ Yes, after its files have been read.

---

❓ **Q2** - **What the video shows**: the whole framework, or one plugin?

➡️ One plugin, the vocoder Sweet Talk, that sings on a Mac and on an iPhone, and ends with "made with SYRUP".

---

❓ **Q3** - **Music**: the skill's own music, or sound made by the SYRUP examples?

➡️ Sound made by the examples, so that people hear the product and no music licence is needed.

---

❓ **Q4** - **When**: now, or once the examples and the website are public?

➡️ Once they are public, so that people who see the video can try it.

---

❓ **Q5** - **Where it is used**: only on the website and in the README, or also in posts?

➡️ On the website and in the README first. The text for posts is prepared, and you post it yourself.

## Acceptance Criteria

- [ ] The skill's files were read before the first run.
- [ ] The video, the poster and the text exist, and every claim in them is true of the current code.
- [ ] The owner has seen and approved them.
