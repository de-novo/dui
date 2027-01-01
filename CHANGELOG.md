# Changelog

English | [한국어](docs/ko/changelog.md) | [简体中文](docs/zh-CN/changelog.md)

All notable changes to this project will be documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] — v0.0.1

- The text of an element that keeps it in a shadow tree, such as the date in a `<relative-time>`, is now drawn. The tree must contain only text and plain `<span>` elements, without a slot or a style sheet of its own. (#3149)
- `dui map --html-dir` no longer stops at one HTML file over 1 MiB, such as a bundle report beside the page. It maps the other pages and names the file with its size and the limit. (#3322)
- With `--server`, a card no longer calls an old text current when a file that git ignores, such as a generated one, changed it. The screen is drawn again once. If its text changes again without a save that dui sees, the card says that it may be old. (#3287)
- With `--server`, a save that changes the text of a page and its stylesheet at once, as with a new Tailwind class, now shows both on screens that are not open. Before, such a card could keep the old text and call it current. (#3395)
- With `--server`, a page no longer stays without its font when the font file is written while dui opens the page once more to keep it open. (#3347)
- With `--server`, the pages of an Astro 7.5 project no longer end with an error. The toolbar of its development server listens for events of `performance`, which dui refused. (#3379)
- `all: initial`, `all: unset` and the like in a style sheet now also reset an inherited style that only a `style` attribute sets, such as `word-spacing` or `text-shadow`. Before, the outer value was drawn. (#3308)
- A blur over text with a background of its own, such as a tag in a covered memo, is now drawn. Before, the text was readable. When dui cannot draw a blur or mask that hides something, the card says `Incomplete: not all is drawn`. (#3310)
- With `--server`, a page is drawn and measured in its own fonts also when the development server built them after `dui map`, as `next dev` does in an app that runs for the first time. Before, the text had another font and the wrong width. (#3266)
- With `--server`, a page that reaches the limit of processor time or memory is no longer opened again and again while nothing is saved. Before, this happened when the server writes something new into each document, as `next dev` does. (#3303)
- With `--server`, a page that cannot stay open is no longer opened again and again. After it ended twice for the same reason with the same files, the card keeps the last complete picture, marked as old, and names the reason until something is saved. (#3255)
- With `--server`, a picture from runs that did not agree on the sizes that the page asked for is no longer called current. It is shown with `Not final` and the reason, until a picture comes whose sizes agree. (#3260)
- A card no longer shows a saved preview or a blank page without a word while the first picture of the page is on its way. It says "Saved preview" or "Waiting to be drawn" until that picture is drawn, also when dui already counts the page as `current`. A picture that is drawn at once shows no such words. (#3237)
- With `--server`, dui no longer asks every second for the open page while the server refuses it. It asks after a saved file, a message of the server or its restart, and the details of the screen have a `Try again` button. (#3231)
- The map of an app with many links no longer blocks the browser viewer on a computer without a graphics card. Links that lie on the same line are now drawn as one line, so they look thinner. (#3129)
- When a style sheet puts two CSS variables next to each other without a space, as in `padding:var(--s)var(--t)`, dui now keeps the values separate. Before, padding, margins or borders could disappear. (#3358)
- With `--server`, the open screen of a page that dui shows in another state, for example its error state because its backend does not answer, no longer fails with `it came to another page` although its picture is right. (#3265)
- On Linux and Windows, a box with `scrollbar-width: thin` now keeps 10 pixels free for its scroll bar, as Chrome does there. Before, it kept 11, so its content was one pixel too narrow. (#3091)
- A list that a page scrolls by itself with `scrollTo` while it opens is now drawn where the page left it, when dui knows its size. Before, it was drawn at its start. Other cases still are, such as rows with text in a font of the system. (#3233)
- With `--server`, a page whose own WebSocket cannot connect, for example because its backend is not running, no longer keeps the other screens of the map waiting. (#3104)
- With `--server`, the pages of Astro and Next.js projects are no longer all marked `Incomplete: content missing` because of the toolbar or indicator that the development server puts into them (`astro-dev-toolbar`, `nextjs-portal`). dui leaves these out. A Next.js page that raised an error keeps the mark. (#3298)
- The browser viewer no longer stops for several seconds at the start of a large map that `dui serve` or `dui open` shows. It now reads the saved model of one screen at a time instead of all screens at once. A static host without the dui server still reads the whole file. (#3129)
- Static HTML sites are no longer refused when a `dialog` contains another `dialog`, when two dialogs would get the same screen name, or when a stylesheet cannot be read (a missing `@import`, an address that is not HTTP or HTTPS). Such stylesheets are listed as unread with their reason. `rel="STYLESHEET"` is now read like `rel="stylesheet"`.
- `dui desktop` now draws a screen that has no route, such as an entry component beside the router. If two screens without a route have the same name, neither is drawn, as before.
- With `--server`, a run that dui cannot follow no longer stays silent. When dui finds no entry file in the project, or the project folder is gone, every card gives that reason, and the run list promises no current page.
- `--server` now follows the development server of an Angular project, and a new route gets a card after a save. Before, no card showed a current page.
- With `--server`, a screen that reaches the limit of 10 seconds of processor time no longer just stays failed. Its card says `Over time limit: try again`, and the details of the screen have a `Try again` button.
- On a computer where each frame takes long, for example without a graphics card, the last screens of a map get their exact pictures after fewer frames.
- Screens with a parameter in their route, such as `/orders/:id`, are now listed under that route instead of their component name, and `dui desktop` draws them. Runs stored earlier are read the same way, and their comments follow. If two screens of a run share the name, it stays as it was. Value sets saved for such a screen in the browser viewer are not listed under the new route.
- With `--server`, a screen with a parameter in its address no longer shows the start page. dui opens it at the address that the selected state gives, or with `mock` as the value, and the card then says `mock data`.
- With `--server`, new pictures keep coming while a file is saved every few seconds, also while the page is still opening. A picture of an older save is marked as old until the last one is there.
- With `--server`, a save in a server component, such as one of a Next.js app, now also shows on screens that are not open. Before, their cards kept the old text and said nothing. When dui cannot tell whether such a picture is old, the card says so until it is drawn again. (#3033)
- A saved map of all screens now keeps where a replay left a screen, with the state, the step and the element. Both viewers show such a link as observed when the card shows that state, and otherwise name the state in the details. Maps saved earlier are read as before; run `dui expand` again to add it.
- With `--server`, a page now writes local days and times in the time zone of the computer, as its server and the browser do. Before it used UTC, so a page could show other days than its server and report hydration errors.
- `dui expand --explore --follow` no longer stops publishing when one path fails. The graph has the other paths and lists the failed one with its reason. The previous graph stays only after a save during the search, an interrupted run or a passed deadline.
- `dui expand --explore --server` no longer ends without a graph when one path fails, and no longer calls that a change of the build. The failed path is listed with its own reason.
- With `--server`, the map of a Next.js app fills while any screen is open, and a Vue file that does not compile is named over the last good picture.
- With `--server`, a Next.js page is drawn after its scripts have started: its charts are there and a click works. Before, the card changed again and again between the page with and without them.
- With a running server, a page whose scripts wait for a size, such as one with a chart, now shows on its first opening as soon as it ran once, labelled as not final. The complete picture takes its place, or the label names the reason why there is none.
- With a running server, a screen whose address ends in any number of segments, such as `/dashboard/*not-found`, now opens with a made-up segment and says `mock data`. A page that the server sends with status 404 is drawn too, and its card says `not found`.
- With `--server`, a page gets the sizes it measured before again when the server only wrote a new id into a script that the page does not display, as `next dev` does for each page it sends. Before, the page that stays open began without them.
- With `--server`, dui no longer keeps loading a screen that the server refuses. Once all cards are at rest, it asks for nothing until the server reports a change or a file is saved.
- With `--server`, the map of a `next dev` app asks for each screen a few times while it fills, not again for every other screen that opens. (#3244)
- With `--server` and `ng serve`, dui no longer makes saves of a template disappear, neither from its own cards nor from the browser beside it. The other cards follow about a second later. A card is not called current when a save was announced and did not arrive.
- A page with a chart, whose scripts ask for many sizes, now gets its complete picture after less work. dui works out the styles for each such question once instead of twice when the widths of the containers are already known, and runs the page no further once all of its texts are measured.
- With `--server`, a page that opens while its server speaks, as `next dev` does, keeps the sizes it was told, unless its document, a picture file or a font changed. Before, each message took all of them away, and a large page such as one with a chart had no time to measure again.
- A page whose element keeps its content in a shadow tree that dui does not draw no longer looks complete. The card says `Incomplete: not all is drawn` and names the element, in both viewers.
- A page with a `<style>`, `<script>`, `<link>` or `<meta>` between `</head>` and `<body>` is now read as a browser reads it: the element belongs to the head. Before, `dui expand` stopped with "cannot parse HTML document completely", and the static map found no stylesheets in such a page.
- With `--server`, a card no longer calls a picture current when the open page asked for a size and got no answer. The last complete picture stays, marked as old, until a fresh page is there.
- `dui desktop` now opens its window at once, also for a large map. Before, an app with large pages kept it away for up to half a minute, or longer on a busy computer. The cards appear one after the other, the selected one first, and a card without its picture says what it waits for.
- A split view, such as a chat with a list beside it, now has the widths it has in Chrome. dui no longer gives up on evenly wrapped messages (`text-wrap: pretty`) that may break a long word when no word is too long, and an element's own `min-width` and `min-height` are no longer lost when a script sets both.
- In an opened map of a React Router app, a save that changes only words between JSX tags, a `className` or the rules of a style sheet no longer runs the project's router again in the background. (#3013)
- `dui desktop` now lists every screen of a map, as the browser viewer does. Before, a screen whose address needs a value, such as `/dashboard/*not-found`, was missing. This also holds for maps that were saved before. (#3228)

[Unreleased]: https://github.com/de-novo/dui/commits/main
