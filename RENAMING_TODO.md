## The app name

"Forge Studio" is a bit generic. My shortlist:

- **Smithy** is my pick. It's the workshop where the forge lives, it's short and friendly, and it works as a tagline: "Smithy, the app builder for gpui-forge." One caveat is that AWS has an API-modeling language called Smithy, but the audiences barely overlap.
- **Bloomery** is the furnace where iron was first smelted from ore into a "bloom" of raw iron to be worked. It's distinctive and a quiet nod to iron and rust, though a little less obvious at first glance.
- **Ironworks** is plain and sturdy, and iron plus oxygen is rust, so it works for a Rust project.

I'd avoid **Anvil** as the app name, since Anvil is an existing drag-and-drop app builder. **Foundry** has the same problem in dev tooling.

## The rest

| Current | Suggested | Why | Backups |
|---|---|---|---|
| Project | **Ingot** | The raw bar you work into shape. Optional, as "Project" is a fine noun. | Workpiece, Billet |
| Start | **Hearth** | Where the fire lives. A home base for recent projects. | Kindle |
| Icons | **Stamps** | Marks you strike onto your project, like a maker's mark. | Hallmarks, Punches |
| Document | **Anvil** | Where text gets hammered out. | Hammer |
| Canvas | **Mold** | The shape you pour your UI into. | Pattern, Swage |
| State | **Temper** | In metallurgy, temper is the state of the metal's hardness. | Bellows, Heat |
| Theme | **Patina** | The surface finish that develops on aged metal. Your most rust-flavored name. | Oxide, Finish |
| Assets | **Ore** | Raw material you refine into the app. | Stock, Stockpile |
| Docs | **Lore** | Short, and fine for "anything you want to write down." | Ledger, Grimoire |
| Project (section) | **Tongs** | What you grip the ingot with to manage and adjust it. | Workbench, Manifest |
| Skeleton App | **Casting** | What comes out of the Mold, rough and ready to be finished. | Bloom, Blank |
| Preview | **Proof** | A proof is a trial piece you check before the real run. | Quench, Assay |

Two notes on these:

- **Mold → Casting** gives you a nice pipeline story: you design in the Mold, and a Casting comes out. Strictly speaking, casting and forging are different processes. If you want to stay purely smithing, use **Bloom** for the skeleton app. A bloom is the rough iron you hammer into the final product.
- **Bellows** for State is a good alternative if you like the metaphor: bellows feed the fire, and state feeds the UI.

## Rust-flavored extras

If you want more rust and oxide jokes, here are some for default themes and libs:

- **Default themes:** Oxide (rust-red dark), Patina (verdigris green), Ember, Slag.
- **Lib/crate ideas:**
  - `forge-flux` for the formatter or cleanup tooling. Flux is what welders use to strip oxide, which is a rust joke.
  - `forge-slag` for lints and diagnostics, since slag is the impurity you skim off.
  - `forge-bellows` for live reload and preview updates.
  - `forge-burnish` for output polish.

## One practical note

Some of these (Ore, Temper, Tongs, Proof) won't be obvious to new users. I'd show the plain function as a subtitle at first, like "Temper · State" or "Ore · Assets", and drop it once people learn the vocabulary.


## Final Decision
The tabs in the main window should all have tooltips that show more about the function of that tab. 

| Current | Suggested | Backups | Final Decision | Tooltip / Description |
|---|---|---|---|---|
| Project | **Ingot** | Workpiece, Billet | Project | A way to manage multiple apps |
| Start | **Hearth** | Kindle | Hearth | Welcome. Load a demo app |
| Icons | **Stamps** | Hallmarks, Punches | Stamps | View Icons and import icons from Iconify |
| Document | **Anvil** | Hammer | Anvil | Edit the loaded document's Forge YAML, and other source files |
| Canvas | **Mold** | Pattern, Swage | Mold | Design the UI Visually |
| State | **Temper** | Bellows, Heat | Temper | Manage the reactive application state here so you can see how it affected the UI in the Canvas |
| Theme | **Patina** | Oxide, Finish | Oxide | Customize the app theme. Not all widget sets support themes |
| Assets | **Ore** | Stock, Stockpile | Stockpile | Manage project assets like images, fonts, and other media. |
| Docs | **Lore** | Ledger, Grimoire | Ledger | Access and write markdown documentation |
| Project (section) | **Tongs** | Workbench, Manifest | Workbench | Manage the current project |
| Skeleton App | **Casting** | Bloom, Blank | Blank | Generate a skeleton app |
| Preview | **Proof** | Quench, Assay | Proof | Preview the app |
| Catalog | **Stock** | Rack, Assay, Inventory, Pattern Book, Alloy | Rack | View and add custom components (widget catalogs)

We should create a ticket for v2.0 where we rename the crates. I'm not sure if I really want to do this, but it would be a breaking change.