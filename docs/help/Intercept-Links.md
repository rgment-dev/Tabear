# Intercept links

Some apps open links in a browser of their own, inside their window. The link never reaches TaBear or your browser. With **Intercept links**, you click as usual and TaBear opens.

It's on Windows and macOS, and it's off to begin with. Turn it on in **Settings › Defaults**, with the switch or with **Choose apps…**

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-en-dark.png"/>
    <img src="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-en-light.png" alt="The Intercept links window: the switch at the top, and below it the apps on this computer and the custom ones, each with its box to tick"/>
  </picture>
</p>

## On a Mac, a permission is missing

When you turn it on, macOS asks you for the **Accessibility** permission: without it, TaBear can't see which link you click.

1. Press **Open System Settings**, in the notice from macOS or in the one from TaBear.
2. In **Privacy & Security › Accessibility**, turn **TaBear** on.

There's nothing to restart: TaBear's notice goes away by itself. If you take the permission back one day, the notice returns and each app opens its links as before.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-permission-en-dark.png"/>
    <img src="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-permission-en-light.png" alt="The Intercept links window on a Mac, turned on, with the notice “A permission is missing” and the button Open System Settings"/>
  </picture>
</p>

## Pick your apps

- **On this computer**: the ones you have that TaBear knows how to intercept. Next to each, how many links TaBear has received from it.
- **Custom**: an app missing from the list. **Add** asks you for it.
- **Not installed**: you can tick them now for when you install them.

A new app on the list always arrives switched off. If one you already ticked changes and TaBear would have to look in more places of it, it shows as **To confirm** and isn't intercepted until you tick it again.

## Add an app

Open it first: when you save, TaBear looks at its window once to recognise it. Then choose which links you want:

| Option | Which links go to TaBear | Example |
| :-- | :-- | :-- |
| **All** | Every link of that app | |
| **Wildcard** | The ones that match the whole pattern, where `*` is any text | `*.mycompany.com/*` |
| **Regex** | The ones that contain what the regular expression describes | `^https://(wiki\|docs)\.mycompany\.com` |

Paste a link below the pattern and you see at once whether it goes to TaBear or stays in the app.

If the app can't be added, the form says why:

| Reason | What to do |
| :-- | :-- |
| The app is closed, minimised or behind another | Open it, leave its window in view and save again |
| It's running as administrator, on Windows | Close it and open it the usual way |
| The Accessibility permission is missing, on a Mac | Turn it on and save again |
| TaBear doesn't recognise its window | That app can't be intercepted |
| It's a browser, a password manager or a remote desktop | TaBear never looks there |

## In a terminal

It also works in the terminal of an app you ticked, such as Orca's. Click a link and it goes to your default browser: if that's TaBear, TaBear opens.

TaBear doesn't read the terminal, so it can't tell where each link goes. That's why they all go out, `localhost` ones too, and why the terminal stays as it was in apps set to **Wildcard** or **Regex**. In Orca, the link menu no longer shows up, and a file path opens straight away.

## What about rules?

They're different things. Here you pick the apps where TaBear gets your clicks. In [[Rules]] you pick which browser opens each link.

## What stays the same

- Dragging a link, selecting text and right-clicking.
- `Ctrl`, `Shift` or `Alt` + click, and `⌘` + click on a Mac: they do whatever the app says.
- On a Mac, the first click on a window behind another: it only brings it to the front.
- Links to your own computer, such as `localhost`, and the ones to the app's own site.
- Pages already open inside the app, and the ones its agent opens.

## If something bothers you

- **A pause**: right-click the tray icon, or the menu bar one on a Mac › **Pause Intercept links**. It lasts until you resume it, hide the icon or restart TaBear. With the icon hidden, turn **Intercept links** off under **Settings › Defaults** instead.
- **A slow app**: if it doesn't answer several clicks in a row in time, TaBear lets it go and tells you. It opens its own links again. To try again, pause and resume.

## What it can't intercept

- Links you tap with a finger or a pen.
- Apps running as administrator, on Windows.
- On a Mac, sometimes, the first clicks in an app you just opened. Shortly after, they reach TaBear.
- Links Windows sends straight to Edge. See [[Troubleshooting|Troubleshooting#teams-or-outlook-open-edge]].

## Your privacy

TaBear only reads links in the apps you ticked, and only when you click. It doesn't store them, and it doesn't read what's in a terminal. The details are in [Privacy](Privacy#intercept-links).
