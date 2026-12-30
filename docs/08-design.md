# Design

Colors, fonts and basic UI rules. Owner-provided values are agreed; do not change them without asking.

## Colors

| Token | Dark | Light |
|---|---|---|
| bg | `#1d2027` | `#eeefea` |
| sidebar | `#191c22` | `#e5e7e0` |
| card | `#262a33` | `#f9f9f6` |
| line | `#343946` | `#d8dbd2` |
| text | `#dcdfe6` | `#2a2e37` |
| muted | `#a3a9b8` | `#565c69` |
| xp | `#85cfac` | `#2b6e50` |
| streak | `#eeb472` | `#8d5210` |
| tiny | `#9ccf94` | `#3d6b35` |
| normal | `#93b9ea` | `#2c5c96` |
| big | `#baa6e6` | `#634aa0` |
| text-on-accent | `#1d2027` | `#ffffff` |

The interface has dark and light themes (see `02-requirements.md`). Use the token for the active theme, not a hard-coded hex value, outside the theme definition.

## Heatmap

Five levels, from no activity (0) to the most activity (4):

| Level | Dark | Light |
|---|---|---|
| 0 | `#323743` | `#dfe2da` |
| 1 | `#3b5750` | `#c1ddce` |
| 2 | `#4f7a68` | `#92c3a9` |
| 3 | `#67a388` | `#5c9f80` |
| 4 | `#85cfac` | `#2b6e50` |

## Fonts

- **Nunito** for the interface and English text.
- **IBM Plex Sans Arabic** for Arabic text.
- Both fonts are bundled locally with the app. Do not load them from the network.

## Basic UI rules

- Cards: border radius 12–16px.
- Click targets: at least 44px.
- Keyboard focus must be visible.
- Task sizes always show a word and XP (for example `Tiny · 5 XP`), never color alone.
