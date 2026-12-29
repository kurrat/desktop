### The Mac's desktop widgets (macos/Widgets).

# Under the number of unread conversations.
widgets-unread = Lukemattomat
# The widgets' headings.
widgets-accounts = Tilit
widgets-inbox = Saapuneet
# Beside the Inbox widget's heading. $count is at least 1.
widgets-unread-count =
    { $count ->
        [one] { $count } lukematon
       *[other] { $count } lukematonta
    }
# Windows, under the Inbox widget's heading while mail waits in Gatekeeper. $n is at least 1.
widgets-gatekeeper = { $n } odottaa Gatekeeperissä

## The gallery where a widget is picked, and what a widget says while Nimbra is closed. Read
## by scripts/widget-strings.py, for macOS: plain text only, no variables or terms.

widgets-gallery-unread = Lukemattomat
widgets-gallery-unread-about = Lukemattomien viestien määrä kaikissa tileissä.
widgets-gallery-accounts = Tilit
widgets-gallery-accounts-about = Kunkin tilisi lukemattomat viestit.
widgets-gallery-inbox = Saapuneet
widgets-gallery-inbox-about = Uusimmat viestisi kaikista tileistä.
widgets-gallery-order = Keskustelut
widgets-gallery-order-grouped = Tileittäin
widgets-gallery-order-together = Kaikki yhdessä
# Subjects of made-up emails, shown in the gallery's pictures.
widgets-gallery-sample-lunch = Lounas torstaina?
widgets-gallery-sample-photos = Kuvia viikonlopulta
widgets-gallery-sample-notes = Muistiinpanot tältä aamulta
# What a widget says while Nimbra is closed.
widgets-closed = Avaa Nimbra nähdäksesi viestisi.
