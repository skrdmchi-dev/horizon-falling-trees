<p align="center">
  <img src="docs/images/title.png" alt="Falling Trees for Horizon" width="580">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Horizon-26.4.1-blue?style=for-the-badge" alt="Horizon 26.4.1">
  <img src="https://img.shields.io/badge/Requires-Physblock-orange?style=for-the-badge" alt="Requires Physblock">
  <img src="https://img.shields.io/badge/License-MIT-green?style=for-the-badge" alt="MIT License">
</p>

<p align="center">
  <b>Chop the base of any tree or giant mushroom and watch the entire canopy realistically topple over as a rigid-body 3D physics structure.</b>
</p>

---

## Showcase

<p align="center">
  <img src="docs/images/falling_trees_forest.png" alt="Oak Tree and Giant Red Mushroom Toppling in Real Forest" width="88%">
  <br>
  <em>An oak tree caught mid-fall at a 35&deg; tilt with apples popping loose beside a freshly felled Giant Red Mushroom in a spruce clearing.</em>
</p>

---

## Features

- **Physics-Driven Tree Felling:** Break any log block (`#fallingtrees:logs`) and the connected trunk + natural leaves (`#fallingtrees:leaves`) automatically assemble into a live **Physblock** rigid body and tip away from the player.
- **Giant Mushroom Support:** Works on **Giant Red &amp; Brown Mushrooms** (`#fallingtrees:stems` &amp; `#fallingtrees:caps`) just like trees!
- **Smart Attachment Handling:** Side-attached cocoa pods (`#fallingtrees:side_attach`), hanging vines (`#fallingtrees:side_hang`, `#fallingtrees:attachments_to_break`), and top-attached snow/carpets (`#fallingtrees:top_attach`) cleanly detach or drop on fall.
- **Brittle Leaves:** Falling leaves automatically splinter and drop apples/saplings when the tree crashes into the ground.
- **Sneak to Bypass:** Hold `Shift` while mining a log to break a single block normally without felling the whole tree (great for building with logs!).

---

## Installation

1. Install **Physblock** (`physblock`) in your Horizon `26.4.1` instance.
2. Download the latest `fallingtrees-*.hmod` from [Releases](../../releases) into `horizon-native-mods/`.
3. Launch via Horizon Launcher.

---

## Credits &amp; License

- Native Horizon physics tree-felling mod powered by `physblock::api::bodies`. Licensed under **MIT**.
