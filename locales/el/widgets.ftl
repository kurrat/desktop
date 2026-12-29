### The Mac's desktop widgets (macos/Widgets).

# Under the number of unread conversations.
widgets-unread = Μη αναγνωσμένα
# The widgets' headings.
widgets-accounts = Λογαριασμοί
widgets-inbox = Εισερχόμενα
# Beside the Inbox widget's heading. $count is at least 1.
widgets-unread-count =
    { $count ->
        [one] { $count } μη αναγνωσμένο
       *[other] { $count } μη αναγνωσμένα
    }
# Windows, under the Inbox widget's heading while mail waits in Gatekeeper. $n is at least 1.
widgets-gatekeeper =
    { $n ->
        [one] { $n } περιμένει στο Gatekeeper
       *[other] { $n } περιμένουν στο Gatekeeper
    }

## The gallery where a widget is picked, and what a widget says while Nimbra is closed. Read
## by scripts/widget-strings.py, for macOS: plain text only, no variables or terms.

widgets-gallery-unread = Μη αναγνωσμένα
widgets-gallery-unread-about = Πόσα μη αναγνωσμένα μηνύματα έχετε, σε όλους τους λογαριασμούς.
widgets-gallery-accounts = Λογαριασμοί
widgets-gallery-accounts-about = Τα μη αναγνωσμένα μηνύματα σε κάθε λογαριασμό σας.
widgets-gallery-inbox = Εισερχόμενα
widgets-gallery-inbox-about = Τα πιο πρόσφατα μηνύματά σας, από όλους τους λογαριασμούς.
widgets-gallery-order = Συζητήσεις
widgets-gallery-order-grouped = Ανά λογαριασμό
widgets-gallery-order-together = Όλες μαζί
# Subjects of made-up emails, shown in the gallery's pictures.
widgets-gallery-sample-lunch = Γεύμα την Πέμπτη;
widgets-gallery-sample-photos = Φωτογραφίες από το Σαββατοκύριακο
widgets-gallery-sample-notes = Σημειώσεις από σήμερα το πρωί
# What a widget says while Nimbra is closed.
widgets-closed = Ανοίξτε το Nimbra για να δείτε τα μηνύματά σας.
