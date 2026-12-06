# Mind — Design Standard

This document gives the visual rules of Mind. Use it for each visual decision. The values come from the Notion macOS app 7.46.1.

Labels: **[I]** = inferred. **[C]** = we calculated it (hex value or contrast ratio). **Open** = this document does not give the value. See section 7.

## 1. Colour

### 1.1 Surfaces
| Token | Light | Dark | Use |
|---|---|---|---|
| `bg-base` | `#FFFFFF` | `#191919` | Page body. |
| `bg-chrome` | `#FBFBFA` [C] | `#191919` | Sidebar. |
| `bg-elevated` | `#FFFFFF` | Open | Menus, popovers, modals. |
| `bg-hover` | `rgba(33,27,23,0.05)` | Translucent white. Open | Hover on rows, buttons, and menu items. |
| `bg-pressed` | `bg-hover` + 0.045 alpha | Open | Pressed controls. |
| Sidebar selected | `rgba(0,0,0,0.03)` | Open | The current page in the sidebar. |
| Text selection | `rgba(35,131,226,0.28)` | Open | Selected text and selected blocks. |
| Modal backdrop | `rgba(15,15,15,0.6)` | `rgba(15,15,15,0.8)` | The area behind a modal. |

Rules:
- Hover and pressed fills are translucent. Thus they work on all surfaces.
- All greys are warm. They have a small brown tint.
- In dark mode, the page and the sidebar have the same colour.

### 1.2 Text
| Token | Light | Dark | Contrast on page [C] | Use |
|---|---|---|---|---|
| `content-primary` | `#2C2C2B` [C] | `#F0EFED` | 14.0:1 / 15.3:1 | Body text, titles. |
| `content-secondary` | `#7D7A75` [C] | `#ADA9A3` | 4.3:1 / 7.5:1 | Labels, sidebar text, icons. |
| `content-tertiary` | `rgba(55,53,47,0.4)` | `#7D7A75` | ≈2.2:1 / 4.1:1 | Placeholders, disabled text. |
| Divider | `rgba(55,53,47,0.09)` | Open | — | Lines between items, table lines. |
| `border-primary` | `#E6E5E3` [C] | Open | — | Input borders, card borders. |

### 1.3 Accent
| Token | Value | Use |
|---|---|---|
| Blue | `#2383E2` | Primary buttons, links, checkboxes. |
| Blue hover | `#0077D4` | Primary button on hover. |
| Blue pressed | `#006BC7` | Primary button when pressed. |
| `blue-80` | ≈ `#2783DE` [C] | Focus ring. |

Blue is the only accent colour in the app frame. All other colours are content colours.

### 1.4 Content colours
You can apply these colours to text and to the highlight behind text. A highlight uses the solid value or the translucent value. The selection of the value is open.

| Option | Text (both modes) | Light, solid | Light, translucent | Dark, solid | Dark, translucent |
|---|---|---|---|---|---|
| default | inherit | none | none | none | none |
| gray | `#7D7A75` | `#F0EFED` | `rgba(42,28,0,.07)` | `#383836` | `rgba(255,255,235,.1)` |
| brown | `#9F765A` | `#F5EDE9` | `rgba(139,46,0,.086)` | `#45362D` | `rgba(255,177,129,.191)` |
| orange | `#D27B2D` | `#FBEBDE` | `rgba(224,101,1,.129)` | `#53361F` | `rgba(255,147,75,.278)` |
| yellow | `#CB9434` | `#F9F3DC` | `rgba(211,168,0,.137)` | `#504425` | `rgba(255,205,75,.239)` |
| green | `#50946E` | `#E8F1EC` | `rgba(0,100,45,.09)` | `#263D30` | `rgba(108,255,172,.156)` |
| blue | `#387DC9` | `#E5F2FC` | `rgba(0,124,215,.094)` | `#233850` | `rgba(67,155,255,.239)` |
| purple | `#9A6BB4` | `#F3EBF9` | `rgba(102,0,178,.078)` | `#3C2D47` | `rgba(200,125,255,.2)` |
| pink | `#C14C8A` | `#FAE9F1` | `rgba(197,0,93,.086)` | `#4E2B3C` | `rgba(255,103,177,.23)` |
| red | `#CF5148` | `#FCE9E7` | `rgba(223,22,0,.094)` | `#502C29` | `rgba(255,104,92,.239)` |

## 2. Typography

### 2.1 Font families
| Token | Stack | Use |
|---|---|---|
| `font-sans` | `system-ui, -apple-system, "Segoe UI", Helvetica, "Apple Color Emoji", Arial, sans-serif` | The UI and the page text. |
| `font-mono` | `Menlo, Courier, monospace` | Code. |

### 2.2 Weights
| Regular | Medium | Semibold | Bold |
|---|---|---|---|
| 450 | 550 | 650 | 750 |

### 2.3 Scale
| Token | Size / line height | Weight | Ratio to body |
|---|---|---|---|
| Page title | 40 / 48 px | 750 | 2.5× |
| Heading 1 | 30 / 39 px | 650 | 1.875× |
| Heading 2 | 24 / 31.2 px | 650 | 1.5× |
| Heading 3 | 20 / 26 px | 650 | 1.25× |
| Heading 4 | 18 / 23.4 px | 650 | 1.125× |
| Page body | 16 / 24 px | regular | 1× |
| UI body | 14 / 20 px | regular | — |
| UI small | 12 / 16 px | regular | — |

Rules:
- Body line height is 1.5. Heading line height is 1.3.
- Sidebar rows use 14 px medium. Sidebar section labels use 12 px.
- iPhone text inputs use 16 px.
- Titles, headings, and body text have no letter spacing.
- The heading margins of the editor are open. The Notion export stylesheet uses a 2rem top margin for Heading 1 and 1.4rem for Heading 2. Its paragraphs use a 0.5em margin.

## 3. Spacing and layout

### 3.1 Base unit
The base unit is 1 px. The spacing steps are 0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 30, 32, 36, 40, 44, 48, 52, 56, 64, 72, 80, and 96 px. Most values in use are multiples of 4.

### 3.2 Containers
| Item | Value |
|---|---|
| Page content width | 900 px maximum, with padding included. On a narrow window, the side padding is `max((width − 900) / 2, 20)`. |
| Page side padding | 96 px on the Mac and 24 px on the iPhone. |
| Sidebar width | 240 px by default. You can set 240–480 px. iPhone: 87% of the screen width, 320 px maximum in landscape. |
| Topbar height | 44 px. |
| Nested block indent | 1.5em (24 px at body size). |
| Modal | In a window narrower than 900 px, a modal uses a compact layout. |

### 3.3 Page header
These values are inferred [I].

| Item | Value |
|---|---|
| Space above the header | 102 px. |
| Title top padding | 20 px. |

### 3.4 Components
| Component | Value |
|---|---|
| Sidebar row | 30 px high, 8 px side padding, 6 px radius, 14 px medium text. |
| Menu | 200 px minimum width. Items have 8 px side padding, 4 px top and bottom padding (12 px on the iPhone), and a 6 px radius. |
| Text input | 28 px high, 3 px × 6 px padding. |
| Large button | 36 px high. Other button sizes are open. |
| Block padding, drag-handle size | Open. |

### 3.5 Radius
The radius steps are 0, 2, 4, 6, 8, 10, 12, 14, 16, 20, and 24 px, plus "full" (9999 px). Rows and menu items use 6 px.

## 4. Texture, atmosphere, and depth

Mind is flat. It has no grain and no page gradient.

| Effect | Value | Use |
|---|---|---|
| `shadow-sm` | `0 4px 12px #42230308, 0 1px 2px #42230308` | Small floating items. |
| `shadow-md` | `0 8px 12px #42230308, 0 2px 6px #42230308` | Menus, popovers. |
| `shadow-lg` | `0 20px 24px #2a1c0012, 0 5px 8px #42230308` | Large floating panels. |
| `shadow-xl` | `0 24px 72px -24px #1b150030, 0 8px 32px #2a1c0012` | Modals. |
| Outline shadow | Each shadow plus a 1 px translucent border ring. The ring is inset in dark mode. | Edges of floating layers. |
| Backdrop blur | `blur(48px)` | One overlay only. |
| Fade mask | `blur(6px)` with a gradient from transparent to black at 40% | The end of a clipped preview. |
| Disabled opacity | 0.4 | Disabled controls. |
| Layer order (z-index) | Overlay 200, modal backdrop 999, system overlay 10000. | Stacking. |

Rules:
- Shadows are warm brown with a very low alpha (3% to 19%).
- Colour, not a shadow, separates the page from the sidebar.
- Your content gives the colour. The app frame stays grey.

## 5. Motion

### 5.1 Tokens
| Token | Value |
|---|---|
| `ease-default` | `cubic-bezier(.45, 0, .55, 1)` |
| `ease-enter` | `cubic-bezier(.33, 1, .68, 1)` |
| `ease-exit` | `cubic-bezier(.55, 0, .45, 1)` |
| `duration-default` | 200 ms |

### 5.2 Use in components
| Transition | Use |
|---|---|
| `background 100ms ease-out` | Hover fills. This is the most frequent transition. |
| `background 150ms ease` | Sidebar row hover. |
| `opacity 100ms ease-out` | Small controls that show and hide. |
| `transform 200ms ease-out` | Small moves. |
| 200 ms `ease` | Sidebar slide. Block-handle fade-in. |
| `transform 0.25s cubic-bezier(.34,1.56,.64,1)` | A spring with overshoot, on a few components only. |
| 35 ms stagger | Breadcrumb items that expand from the centre. |

Motion in Mind is short and plain. Hover fills take 100–150 ms. Panels take 200 ms.

### 5.3 Reduced motion
- The trigger is the OS "reduce motion" setting.
- All transitions and animations change to 0.01 ms. Each animation plays one time only.
- Scroll jumps become instant.

## 6. Accessibility floor

| Area | Rule |
|---|---|
| Focus | A 2 px solid blue outline (`blue-80`) shows on keyboard focus only. |
| Body contrast | Primary text is 14.0:1 (light) and 15.3:1 (dark). It passes WCAG AA and AAA. [C] |
| Secondary text | 4.3:1 in light mode. This is near the AA limit of 4.5:1. [C] |
| Placeholder text | ≈2.2:1 in light mode. This is below AA. Use it only for placeholders and disabled text. [C] |
| Accent | Blue on white is 3.9:1. It passes the 3:1 limit for controls. It fails the 4.5:1 limit for small text. [C] |
| Content colours | On white, all text colours except pink are below 4.5:1. Yellow is the lowest at 2.7:1. [C] |
| Text size | UI text is 12 px minimum. Page body text is 16 px. |
| Motion | Full reduced-motion support (5.3). |

## 7. Open values

This document does not have these values. Read them from the Notion app, or set them for Mind, before the tasks that use them. The task IDs are from `05-build-plan.md`.

| Value | Tasks |
|---|---|
| Dark mode: `bg-elevated` (Notion token "gray 140"), `bg-hover`, `bg-pressed`, sidebar selected, text selection, divider, `border-primary` (Notion token "gray 120") | 1.12 |
| Block padding, drag-handle size, heading margins in the editor, button sizes | 2.2, 2.5 |
| Slash menu, format toolbar, callout, code block, and table block | 2.2 to 2.7 |
| Highlight: the solid value or the translucent value | 2.3 |
| Table view and board view | 3.2 |
