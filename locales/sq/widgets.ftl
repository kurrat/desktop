### The Mac's desktop widgets (macos/Widgets).

# Under the number of unread conversations.
widgets-unread = Të palexuara
# The widgets' headings.
widgets-accounts = Llogaritë
widgets-inbox = Kutia hyrëse
# Beside the Inbox widget's heading. $count is at least 1.
widgets-unread-count =
    { $count ->
        [one] { $count } e palexuar
       *[other] { $count } të palexuara
    }
# Windows, under the Inbox widget's heading while mail waits in Gatekeeper. $n is at least 1.
widgets-gatekeeper =
    { $n ->
        [one] { $n } pret në Gatekeeper
       *[other] { $n } presin në Gatekeeper
    }

## The gallery where a widget is picked, and what a widget says while Nimbra is closed. Read
## by scripts/widget-strings.py, for macOS: plain text only, no variables or terms.

widgets-gallery-unread = Të palexuara
widgets-gallery-unread-about = Sa mesazhe të palexuara keni, në të gjitha llogaritë.
widgets-gallery-accounts = Llogaritë
widgets-gallery-accounts-about = Mesazhet e palexuara në secilën nga llogaritë tuaja.
widgets-gallery-inbox = Kutia hyrëse
widgets-gallery-inbox-about = Mesazhet tuaja më të reja, nga të gjitha llogaritë.
widgets-gallery-order = Bisedat
widgets-gallery-order-grouped = Sipas llogarisë
widgets-gallery-order-together = Të gjitha bashkë
# Subjects of made-up emails, shown in the gallery's pictures.
widgets-gallery-sample-lunch = Drekë të enjten?
widgets-gallery-sample-photos = Foto nga fundjava
widgets-gallery-sample-notes = Shënime nga ky mëngjes
# What a widget says while Nimbra is closed.
widgets-closed = Hapni Nimbra-n për të parë mesazhet tuaja.
