// Nimbra's desktop widgets: Unread, Accounts and Inbox.
//
// macOS starts this program when a widget has to be drawn, and ends it after. It opens none
// of Nimbra's files: it asks the running app what to show (`Nimbra.ask`, answered by
// `src/widgets.rs`) and draws that. macOS keeps the picture until the app has it drawn again.
// It is started for a press of one of the Inbox widget's buttons too (`PressIntent`), which it
// passes on to the app.

import AppIntents
import SwiftUI
import WidgetKit

@main
struct NimbraWidgets: WidgetBundle {
    var body: some Widget {
        UnreadWidget()
        AccountsWidget()
        InboxWidget()
    }
}

struct UnreadWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "unread", provider: Provider(kind: "unread")) { entry in
            Frame(entry: entry, sky: true) { UnreadView(content: $0, now: entry.date) }
        }
        .configurationDisplayName("widgets-gallery-unread")
        .description("widgets-gallery-unread-about")
        .supportedFamilies([.systemSmall])
    }
}

struct AccountsWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "accounts", provider: Provider(kind: "accounts")) { entry in
            Frame(entry: entry) { AccountsView(content: $0) }
        }
        .configurationDisplayName("widgets-gallery-accounts")
        .description("widgets-gallery-accounts-about")
        .supportedFamilies([.systemSmall, .systemMedium])
    }
}

struct InboxWidget: Widget {
    var body: some WidgetConfiguration {
        AppIntentConfiguration(
            kind: "inbox", intent: InboxOptions.self, provider: InboxProvider()
        ) { entry in
            Frame(entry: entry, sky: entry.content?.list.conversations.isEmpty == true) {
                InboxView(content: $0, together: entry.together)
            }
        }
        .configurationDisplayName("widgets-gallery-inbox")
        .description("widgets-gallery-inbox-about")
        .supportedFamilies([.systemMedium, .systemLarge])
    }
}

/// How a large Inbox widget lists the mail of several accounts, chosen on each widget (Edit
/// Widget in its menu).
enum Order: String, AppEnum {
    case grouped, together

    static let typeDisplayRepresentation: TypeDisplayRepresentation = "widgets-gallery-order"
    static let caseDisplayRepresentations: [Order: DisplayRepresentation] = [
        .grouped: "widgets-gallery-order-grouped",
        .together: "widgets-gallery-order-together",
    ]
}

struct InboxOptions: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "widgets-gallery-inbox"

    @Parameter(title: "widgets-gallery-order", default: .grouped) var order: Order

    /// A medium one has no room to group anything, so nothing to choose.
    static var parameterSummary: some ParameterSummary {
        When(widgetFamily: .equalTo, .systemLarge) {
            Summary { \.$order }
        } otherwise: {
            Summary()
        }
    }
}

// MARK: What they show

/// What the app answers (`Content` in `src/widgets.rs`), in its own language.
struct Content: Decodable {
    struct Account: Decodable {
        var name: String
        /// With room in a small widget, and what tells it apart without colours.
        var short: String
        var letter: String
        var count: String
        var unread: Bool
        var color: String?
        var link: String
    }

    struct Conversation: Decodable {
        var sender: String
        var subject: String
        var time: String
        var unread: Bool
        var initials: String
        /// The two colours behind the initials.
        var tone: [String]
        var link: String
        /// Opens it with a reply to write.
        var reply: String
        /// Whether its buttons do something.
        var acts: Bool
        /// The account it is in, with several.
        var account: Account?
    }

    struct Group: Decodable {
        var account: Account
        var conversations: [Conversation]
    }

    /// The Inbox widget's: the newest of every account, and with several accounts, what a
    /// large one shows instead, each under its account, with those it has no room for.
    struct List: Decodable {
        var conversations: [Conversation] = []
        var groups: [Group] = []
        var rest: [Account] = []
    }

    /// What a button did to a conversation, which has left the list, and in how many
    /// milliseconds Undo goes.
    struct Pressed: Decodable {
        var said: String
        var sender: String
        var link: String
        var after: Double
    }

    var title: String
    var count: String
    var caption: String
    var accounts: [Account]
    var list = List()
    var pressed: Pressed?
    var empty: String
    var unread: String
    var done = ""
    var reply = ""
    var undo = ""

    /// Made-up mail, for the gallery and for the grey shapes macOS draws first. Looking at the
    /// gallery never has the user's mail drawn, and so kept by macOS.
    private static let accounts = [
        account("Gmail", "G", 8, "#8b7cff"),
        account("Studio", "S", 4, "#e8590c"),
        account("iCloud", "I", 0, "#2f9e44"),
    ]
    private static let conversations = [
        conversation(
            "Jonas Weber", "JW", ["#ffd08a", "#f07d2e"],
            String(localized: "widgets-gallery-sample-lunch"), true, accounts[0]),
        conversation(
            "Aiko Tanaka", "AT", ["#ff9cc8", "#e0457f"],
            String(localized: "widgets-gallery-sample-photos"), true, accounts[1]),
        conversation(
            "Lena Novak", "LN", ["#9b8cff", "#5b47e0"],
            String(localized: "widgets-gallery-sample-notes"), false, accounts[2]),
    ]
    private static let madeUp = Content(
        title: "",
        count: "12",
        caption: String(localized: "widgets-gallery-unread"),
        accounts: accounts,
        list: List(
            conversations: conversations,
            groups: zip(accounts, conversations).map {
                Group(account: $0, conversations: [$1])
            }),
        empty: "",
        unread: "")

    private static func account(
        _ name: String, _ letter: String, _ count: Int, _ color: String
    ) -> Account {
        Account(
            name: name, short: name, letter: letter, count: "\(count)", unread: count > 0,
            color: color, link: "")
    }

    private static func conversation(
        _ sender: String, _ initials: String, _ tone: [String], _ subject: String, _ unread: Bool,
        _ account: Account
    ) -> Conversation {
        Conversation(
            sender: sender, subject: subject, time: "", unread: unread, initials: initials,
            tone: tone, link: sender, reply: "", acts: true, account: account)
    }

    /// The sample as the widget of this kind has it.
    static func sample(of kind: String) -> Content {
        var content = madeUp
        switch kind {
        case "accounts": content.title = String(localized: "widgets-gallery-accounts")
        case "inbox":
            content.title = String(localized: "widgets-gallery-inbox")
            content.caption = ""
        default: content.accounts.removeAll { !$0.unread }
        }
        return content
    }
}

struct Entry: TimelineEntry {
    let date: Date
    /// Nothing while Nimbra is closed.
    let content: Content?
    var together = false
}

/// `Provider`, for a widget with a choice of its own.
struct InboxProvider: AppIntentTimelineProvider {
    private let provider = Provider(kind: "inbox")

    func placeholder(in context: Context) -> Entry { provider.placeholder(in: context) }

    func snapshot(for options: InboxOptions, in context: Context) async -> Entry {
        await withCheckedContinuation { done in
            provider.getSnapshot(in: context) { entry in
                done.resume(returning: chosen(options, entry))
            }
        }
    }

    func timeline(for options: InboxOptions, in context: Context) async -> Timeline<Entry> {
        await withCheckedContinuation { done in
            provider.getTimeline(in: context) { timeline in
                done.resume(
                    returning: Timeline(
                        entries: timeline.entries.map { chosen(options, $0) },
                        policy: timeline.policy))
            }
        }
    }

    private func chosen(_ options: InboxOptions, _ entry: Entry) -> Entry {
        var entry = entry
        entry.together = options.order == .together
        return entry
    }
}

struct Provider: TimelineProvider {
    let kind: String

    func placeholder(in context: Context) -> Entry {
        Entry(date: .now, content: .sample(of: kind))
    }

    func getSnapshot(in context: Context, completion: @escaping (Entry) -> Void) {
        if context.isPreview {
            return completion(Entry(date: .now, content: .sample(of: kind)))
        }
        DispatchQueue.global(qos: .userInitiated).async {
            completion(Entry(date: .now, content: Nimbra.ask(kind)))
        }
    }

    /// Drawn again when the app asks (`Reload.swift`), and past midnight, when "9:41" becomes
    /// "Yesterday". With Nimbra closed it is asked again now and then: opening it has them
    /// drawn at once.
    func getTimeline(in context: Context, completion: @escaping (Timeline<Entry>) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let content = Nimbra.ask(kind)
            let midnight = Calendar.current.nextDate(
                after: .now, matching: DateComponents(hour: 0, minute: 1),
                matchingPolicy: .nextTime)
            let next = content == nil ? nil : midnight
            completion(
                Timeline(
                    entries: entries(content, until: midnight),
                    policy: .after(next ?? .now.addingTimeInterval(30 * 60))))
        }
    }

    /// What it shows from now on, worked out at once: macOS moves from one to the next by
    /// itself, and only counts asking the app again.
    private func entries(_ content: Content?, until midnight: Date?) -> [Entry] {
        let now = Date.now
        guard let content else { return [Entry(date: now, content: nil)] }
        // The sun moves on.
        if kind == "unread" {
            let end = midnight ?? now
            return stride(from: now, to: max(end, now.addingTimeInterval(1)), by: 20 * 60).map {
                Entry(date: $0, content: content)
            }
        }
        // Undo goes.
        var later: [Entry] = []
        if let pressed = content.pressed {
            var content = content
            content.pressed = nil
            later = [Entry(date: now.addingTimeInterval(pressed.after / 1000), content: content)]
        }
        return [Entry(date: now, content: content)] + later
    }
}

/// A button of the Inbox widget: tells the app which, and on what conversation. macOS draws the
/// widget again once this returns. Not offered in Shortcuts or Spotlight.
struct PressIntent: AppIntent {
    static let title: LocalizedStringResource = "widgets-gallery-inbox"
    static let isDiscoverable = false

    /// The word the app knows it by (`Press` in `src/widgets.rs`).
    @Parameter(title: "widgets-gallery-inbox") var press: String
    @Parameter(title: "widgets-gallery-inbox") var link: String

    init() {}

    init(_ press: String, _ link: String) {
        self.press = press
        self.link = link
    }

    func perform() async throws -> some IntentResult {
        // With Nimbra closed nothing is done, and the widget drawn next says to open it.
        _ = Nimbra.tell("\(press) \(link)")
        return .result()
    }
}

enum Nimbra {
    /// Its socket (`SOCKET` in `src/widgets.rs`), under the user's own home folder: this
    /// program's is its sandbox's. The one thing outside it that `widgets.entitlements` lets
    /// it reach.
    private static let socketPath = getpwuid(getuid())?.pointee.pw_dir.map {
        String(cString: $0) + "/Library/Application Support/Nimbra/widget.sock"
    }

    /// Asks the running app what the widget of this kind shows. Nothing when it is closed or
    /// says nothing in time. Blocking.
    static func ask(_ kind: String) -> Content? {
        tell(kind).flatMap { try? JSONDecoder().decode(Content.self, from: $0) }
    }

    /// Says a line to the running app, and gives what it answers. Blocking.
    static func tell(_ line: String) -> Data? {
        guard let socketPath else { return nil }
        let connection = socket(AF_UNIX, SOCK_STREAM, 0)
        guard connection >= 0 else { return nil }
        defer { close(connection) }
        var patience = timeval(tv_sec: 5, tv_usec: 0)
        let size = socklen_t(MemoryLayout<timeval>.size)
        setsockopt(connection, SOL_SOCKET, SO_RCVTIMEO, &patience, size)
        setsockopt(connection, SOL_SOCKET, SO_SNDTIMEO, &patience, size)
        var one: Int32 = 1
        setsockopt(
            connection, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))

        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let path = Array(socketPath.utf8CString)
        guard path.count <= MemoryLayout.size(ofValue: address.sun_path) else { return nil }
        withUnsafeMutableBytes(of: &address.sun_path) { room in
            path.withUnsafeBytes { room.copyMemory(from: $0) }
        }
        let connected = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(connection, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard connected == 0 else { return nil }

        let line = Array((line + "\n").utf8)
        guard write(connection, line, line.count) == line.count else { return nil }
        var answer = Data()
        var chunk = [UInt8](repeating: 0, count: 16 * 1024)
        while true {
            let count = read(connection, &chunk, chunk.count)
            if count < 0 { return nil }
            if count == 0 { break }
            answer.append(contentsOf: chunk[..<count])
        }
        return answer
    }
}

// MARK: How they look

/// What every widget has: its background, and what it says while Nimbra is closed.
struct Frame<Inside: View>: View {
    let entry: Entry
    var sky = false
    @ViewBuilder let inside: (Content) -> Inside

    var body: some View {
        Group {
            if let content = entry.content {
                inside(content)
            } else {
                VStack(alignment: .leading, spacing: 0) {
                    Mark()
                    Spacer()
                    Text("widgets-closed")
                        .font(.system(size: 13))
                        .foregroundStyle(Ink.second)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            }
        }
        .widgetURL(URL(string: "nimbra://inbox"))
        .containerBackground(for: .widget) {
            if sky, entry.content != nil { Sky() } else { Ink.surface }
        }
    }
}

struct UnreadView: View {
    let content: Content
    let now: Date

    private var none: Bool { content.count == "0" }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Spacer()
            if none {
                Text(verbatim: "Inbox Zero.")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(Ink.onSky)
            } else {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Text(content.count)
                        .font(.system(size: 36, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(Ink.onSky)
                        .contentTransition(.numericText())
                    // "Unread", after the number.
                    Text(content.caption.lowercased())
                        .font(.system(size: 13))
                        .foregroundStyle(Ink.onSkySecond)
                }
                .minimumScaleFactor(0.5)
            }
        }
        .lineLimit(1)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .background { Day(now: now).padding(-16) }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            ([none ? "Inbox Zero." : "\(content.count) \(content.caption)"]
                + content.accounts.map { "\($0.name), \($0.count)" }).joined(separator: "; "))
    }
}

/// The sun on its way over the horizon at this time of day, or the moon at night, as over the
/// app's Inbox Zero (`src/daylight.rs`).
struct Day: View {
    let now: Date
    private static let sunrise = 6.0
    private static let sunset = 18.0

    var body: some View {
        GeometryReader { space in
            let ground = space.size.height * 0.56
            let time = Calendar.current.dateComponents([.hour, .minute], from: now)
            let hours = Double(time.hour ?? 12) + Double(time.minute ?? 0) / 60
            let day = (Self.sunrise..<Self.sunset).contains(hours)
            let up = day ? Self.sunrise : Self.sunset
            let gone = (hours - up + 24).truncatingRemainder(dividingBy: 24) / 12
            Path { path in
                path.move(to: place(0, space.size.width, ground))
                for step in 1...40 {
                    path.addLine(to: place(Double(step) / 40, space.size.width, ground))
                }
            }
            .stroke(
                Color.white.opacity(0.38),
                style: StrokeStyle(lineWidth: 1.5, lineCap: .round, dash: [1, 5]))
            Rectangle()
                .fill(Color.white.opacity(0.45))
                .frame(height: 1)
                .offset(y: ground)
            Sun(size: 34, moon: !day)
                .position(place(gone, space.size.width, ground))
        }
        .accessibilityHidden(true)
    }

    /// Where it is, `gone` of the way from one side to the other.
    private func place(_ gone: Double, _ width: CGFloat, _ ground: CGFloat) -> CGPoint {
        let low = ground - 14
        let high = 34.0
        return CGPoint(
            x: 24 + gone * (width - 48), y: low - (low - high) * (1 - pow(2 * gone - 1, 2)))
    }
}

struct Sun: View {
    let size: CGFloat
    var moon = false
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        if moon {
            Image(systemName: "moon.fill")
                .font(.system(size: size * 0.85))
                .foregroundStyle(mode == .accented ? .white : Color(hex: "#f5f3ef")!)
                .shadow(color: .white.opacity(mode == .accented ? 0 : 0.15), radius: 11)
        } else if mode == .accented {
            Circle().fill(.white).frame(width: size, height: size).widgetAccentable()
        } else {
            Circle()
                .fill(
                    LinearGradient(
                        colors: [Color(hex: "#fffaf0")!, Color(hex: "#ffc27a")!],
                        startPoint: .top, endPoint: .bottom)
                )
                .frame(width: size, height: size)
                .shadow(color: Color(hex: "#ffc98a")!.opacity(0.45), radius: 11)
        }
    }
}

/// The app's Inbox Zero sky (`AURORA` in `src/list.rs`). macOS leaves it out where it draws the
/// widget in one colour.
struct Sky: View {
    var body: some View {
        ZStack {
            Color(hex: "#0a0912")!
            glow("#6b4dff", 0.9, .bottomLeading, .topTrailing, 0.62)
            glow("#ffa94d", 0.35, .bottomTrailing, .topLeading, 0.5)
            glow("#ff4fa0", 0.55, .bottom, .top, 0.42)
            glow("#3fa9ff", 0.22, .bottomTrailing, .topLeading, 0.4)
        }
    }

    private func glow(
        _ color: String, _ strength: Double, _ from: UnitPoint, _ to: UnitPoint, _ reach: Double
    ) -> some View {
        let color = Color(hex: color)!
        return LinearGradient(
            stops: [
                .init(color: color.opacity(strength), location: 0),
                .init(color: color.opacity(0), location: reach),
            ], startPoint: from, endPoint: to)
    }
}

struct AccountsView: View {
    let content: Content
    @Environment(\.widgetFamily) private var family

    /// How many a column has room for: a small widget has no heading.
    private var rows: Int { family == .systemSmall ? 5 : 4 }

    /// The accounts of each column: one in a small widget, and in a medium one too until
    /// they need two, as long as each other. What has no room is counted in the last place.
    private var columns: [[Content.Account]] {
        let small = family == .systemSmall
        let room = small || content.accounts.count <= rows ? rows : 2 * rows
        var shown = content.accounts
        if shown.count > room {
            let left = shown.count - (room - 1)
            shown = shown.prefix(room - 1) + [
                Content.Account(
                    name: "+\(left)", short: "+\(left)", letter: "", count: "", unread: false,
                    link: "nimbra://inbox")
            ]
        }
        let length = shown.count <= rows ? rows : (shown.count + 1) / 2
        return stride(from: 0, to: shown.count, by: length).map {
            Array(shown[$0..<min($0 + length, shown.count)])
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if family != .systemSmall {
                Heading(content.title)
            }
            HStack(alignment: .top, spacing: 24) {
                ForEach(Array(columns.enumerated()), id: \.offset) { _, accounts in
                    VStack(alignment: .leading, spacing: family == .systemSmall ? 10 : 9) {
                        ForEach(Array(accounts.enumerated()), id: \.offset) { _, account in
                            Opens(account.link) { row(account) }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func row(_ account: Content.Account) -> some View {
        HStack(spacing: 7) {
            if !account.count.isEmpty {
                Letter(letter: account.letter, color: account.color)
            }
            Text(account.short)
                .foregroundStyle(account.count.isEmpty ? Ink.second : Ink.first)
            Spacer(minLength: 4)
            Text(account.count)
                .fontWeight(account.unread ? .semibold : .regular)
                .monospacedDigit()
                .foregroundStyle(account.unread ? Ink.first : Ink.third)
                .contentTransition(.numericText())
        }
        .font(.system(size: 13))
        .lineLimit(1)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            account.count.isEmpty ? account.name : "\(account.name), \(account.count)")
    }
}

struct InboxView: View {
    let content: Content
    let together: Bool
    @Environment(\.widgetFamily) private var family

    private var large: Bool { family == .systemLarge }
    private var room: Int { large ? 6 : 3 }
    private var grouped: Bool { large && !together && !content.list.groups.isEmpty }

    var body: some View {
        if content.list.conversations.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                Spacer()
                Text(content.empty)
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(Ink.onSky)
                if let pressed = content.pressed {
                    undo(pressed, Ink.onSkySecond, Ink.onSky)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(alignment: .topTrailing) {
                Sun(size: 44).padding(.trailing, large ? 50 : 40).padding(.top, large ? 50 : 14)
                    .accessibilityHidden(true)
            }
        } else if grouped {
            groups
        } else {
            list
        }
    }

    /// Each conversation under its account, and the accounts there is no room for, counted.
    private var groups: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(content.list.groups.enumerated()), id: \.element.account.link) {
                place, group in
                if place > 0 {
                    // Without the accounts below, their place is kept for Undo: nothing moves
                    // under the pointer as it comes and goes.
                    Spacer(minLength: 6).frame(maxHeight: content.list.rest.isEmpty ? 12 : 20)
                }
                Opens(group.account.link) { heading(group.account) }
                ForEach(group.conversations, id: \.link) { row($0).frame(height: 36) }
            }
            Spacer(minLength: 0)
            if let pressed = content.pressed {
                undo(pressed, Ink.second, Ink.accent)
            } else if !content.list.rest.isEmpty {
                rest
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    /// What was just done, with Undo, for a few seconds.
    private func undo(
        _ pressed: Content.Pressed, _ said: some ShapeStyle, _ button: some ShapeStyle
    ) -> some View {
        HStack(spacing: 5) {
            Image(systemName: "checkmark")
                .font(.system(size: 10, weight: .semibold))
                .foregroundStyle(said)
                .accessibilityHidden(true)
            Text(pressed.said)
                .foregroundStyle(said)
            Button(intent: PressIntent("undo", pressed.link)) {
                Text(content.undo)
                    .fontWeight(.semibold)
                    .foregroundStyle(button)
                    .widgetAccentable()
                    .padding(.horizontal, 5)
                    .frame(maxHeight: .infinity)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .layoutPriority(1)
            .accessibilityLabel("\(content.undo), \(pressed.sender)")
        }
        .font(.system(size: 12))
        .lineLimit(1)
        .frame(height: 18)
    }

    private func heading(_ account: Content.Account) -> some View {
        HStack(spacing: 6) {
            Letter(letter: account.letter, color: account.color, size: 16)
            Text(account.short)
                .fontWeight(.semibold)
                .foregroundStyle(Ink.first)
            Spacer(minLength: 4)
            if account.unread {
                Text(account.count)
                    .monospacedDigit()
                    .foregroundStyle(Ink.second)
                    .contentTransition(.numericText())
            }
        }
        .font(.system(size: 12))
        .lineLimit(1)
        .frame(height: 18)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(account.name), \(account.count)")
        .accessibilityAddTraits(.isHeader)
    }

    private var rest: some View {
        HStack(spacing: 14) {
            ForEach(content.list.rest.prefix(2), id: \.link) { account in
                Opens(account.link) {
                    HStack(spacing: 5) {
                        Letter(letter: account.letter, color: account.color, size: 16)
                        Text(account.short)
                            .foregroundStyle(Ink.second)
                        Text(account.count)
                            .fontWeight(.semibold)
                            .monospacedDigit()
                            .foregroundStyle(Ink.first)
                            .layoutPriority(1)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(account.name), \(account.count)")
                }
            }
            if content.list.rest.count > 2 {
                Text(verbatim: "+\(content.list.rest.count - 2)")
                    .foregroundStyle(Ink.second)
            }
        }
        .font(.system(size: 12))
        .lineLimit(1)
        .frame(height: 18)
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Heading(content.title)
                Spacer()
                if let pressed = content.pressed {
                    undo(pressed, Ink.second, Ink.accent).padding(.trailing, -5)
                } else {
                    Text(content.caption)
                        .font(.system(size: 12))
                        .foregroundStyle(Ink.second)
                        .contentTransition(.numericText())
                }
            }
            .frame(height: 18)
            .padding(.bottom, 6)
            let shown = content.list.conversations.prefix(room)
            ForEach(Array(shown.enumerated()), id: \.element.link) { place, conversation in
                if place > 0 {
                    // A full widget shares out what height is left; the few rows of another
                    // stay together at the top.
                    Spacer(minLength: shown.count < room ? 6 : 0)
                }
                row(conversation)
                    .frame(height: large ? 42 : 34)
            }
            if shown.count < room {
                Spacer(minLength: 0)
                    .layoutPriority(1)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func row(_ conversation: Content.Conversation) -> some View {
        HStack(spacing: 8) {
            Opens(conversation.link) { mail(conversation) }
            if conversation.acts {
                press("done", "checkmark", content.done, conversation)
                if large {
                    // Opens Nimbra: nothing can be typed in a widget.
                    Opens(conversation.reply) { Self.button("arrowshape.turn.up.left") }
                        .accessibilityLabel("\(content.reply), \(conversation.sender)")
                }
            }
        }
    }

    private func mail(_ conversation: Content.Conversation) -> some View {
        HStack(spacing: 8) {
            Face(
                initials: conversation.initials, tone: conversation.tone,
                size: large && !grouped ? 32 : 28)
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 6) {
                    Text(conversation.sender)
                        .font(
                            .system(size: 13, weight: conversation.unread ? .semibold : .regular))
                        .foregroundStyle(Ink.first)
                        .layoutPriority(1)
                    // Grouped, it is under its account's name.
                    if !grouped, let account = conversation.account {
                        HStack(spacing: 4) {
                            Letter(letter: account.letter, color: account.color, size: 14)
                            Text(account.short)
                                .font(.system(size: 11))
                                .foregroundStyle(Ink.second)
                        }
                    }
                }
                Text(conversation.subject)
                    .font(.system(size: 12))
                    .foregroundStyle(Ink.second)
            }
            Spacer(minLength: 0)
        }
        .lineLimit(1)
        .privacySensitive()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            [
                conversation.unread ? content.unread : "", conversation.sender, conversation.time,
                conversation.subject, conversation.account?.name ?? "",
            ].filter { !$0.isEmpty }.joined(separator: ", "))
    }

    private func press(
        _ press: String, _ symbol: String, _ name: String, _ conversation: Content.Conversation
    ) -> some View {
        Button(intent: PressIntent(press, conversation.link)) {
            Self.button(symbol)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(name), \(conversation.sender)")
    }
}

extension InboxView {
    private static func button(_ symbol: String) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 12, weight: .semibold))
            .foregroundStyle(Ink.first)
            .frame(width: 26, height: 26)
            .background(Circle().fill(Ink.button))
            .contentShape(Circle())
    }
}

/// Someone's initials on their colours, as in the app's list.
struct Face: View {
    let initials: String
    let tone: [String]
    let size: CGFloat
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let colors = tone.compactMap { Color(hex: $0) }
        Text(initials)
            .font(.system(size: size * 0.38, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background {
                if mode == .accented {
                    Circle().fill(.white.opacity(0.26))
                } else {
                    Circle().fill(
                        LinearGradient(
                            colors: colors, startPoint: .topLeading, endPoint: .bottomTrailing))
                }
            }
            .accessibilityHidden(true)
    }
}

/// An account's letter in a ring of its colour: the letter is left where macOS draws every
/// colour the same.
struct Letter: View {
    let letter: String
    let color: String?
    var size: CGFloat = 18
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ring = mode == .accented ? .white.opacity(0.7) : color.flatMap { Color(hex: $0) }
        Text(letter)
            .font(.system(size: (size * 0.56).rounded(), weight: .semibold))
            .foregroundStyle(Ink.first)
            .frame(width: size, height: size)
            .overlay(Circle().strokeBorder(ring ?? Ink.accent, lineWidth: 1.5))
            .accessibilityHidden(true)
    }
}

/// Opens a link in Nimbra where macOS lets part of a widget be clicked: a small one is
/// clicked whole (`widgetURL`).
struct Opens<Label: View>: View {
    let link: String
    let label: Label
    @Environment(\.widgetFamily) private var family

    init(_ link: String, @ViewBuilder label: () -> Label) {
        self.link = link
        self.label = label()
    }

    var body: some View {
        if family != .systemSmall, let url = URL(string: link) {
            Link(destination: url) { label.contentShape(Rectangle()) }
        } else {
            label
        }
    }
}

struct Heading: View {
    let title: String

    init(_ title: String) {
        self.title = title
    }

    var body: some View {
        Text(title)
            .font(.system(size: 14, weight: .semibold))
            .foregroundStyle(Ink.accent)
            .widgetAccentable()
            .lineLimit(1)
    }
}

/// Nimbra's mark, as in the menu bar.
struct Mark: View {
    var body: some View {
        if let path = Bundle.main.url(forResource: "mark", withExtension: "png"),
            let image = NSImage(contentsOf: path)
        {
            Image(nsImage: image)
                .renderingMode(.template)
                .resizable()
                .scaledToFit()
                .foregroundStyle(Ink.accent)
                .widgetAccentable()
                .frame(height: 18)
                .accessibilityHidden(true)
        }
    }
}

/// Nimbra's own colours (`src/theme.rs`), light and dark.
enum Ink {
    static let surface = pair(0xFFFFFF, 0x0E0E14)
    static let first = Shade(color: pair(0x17161C, 0xF5F3EF), strength: 1)
    static let second = Shade(color: pair(0x6A6872, 0x918F9A), strength: 0.7)
    static let third = Shade(color: pair(0x6F6D7A, 0x898895), strength: 0.7)
    static let accent = pair(0x6E5CF6, 0x8B7CFF)
    /// Behind a button's symbol.
    static let button = Shade(color: pair(0x17161C, 0xF5F3EF).opacity(0.08), strength: 0.18)
    /// On `Sky`, light and dark alike.
    static let onSky = Color.white
    static let onSkySecond = Shade(color: .white.opacity(0.74), strength: 0.7)

    private static func pair(_ light: UInt32, _ dark: UInt32) -> Color {
        Color(
            nsColor: NSColor(name: nil) { appearance in
                let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
                return NSColor(rgb: isDark ? dark : light)
            })
    }
}

/// A colour of text. Behind a window, and in the clear and tinted styles, macOS paints a widget
/// in one colour and keeps only how opaque each part is: there, what matters less is fainter.
struct Shade: ShapeStyle {
    let color: Color
    let strength: Double

    func resolve(in environment: EnvironmentValues) -> Color {
        environment.widgetRenderingMode == .accented ? .white.opacity(strength) : color
    }
}

extension Color {
    /// `#rrggbb`, or nothing.
    init?(hex: String) {
        guard hex.hasPrefix("#"), hex.count == 7, let rgb = UInt32(hex.dropFirst(), radix: 16)
        else { return nil }
        self.init(nsColor: NSColor(rgb: rgb))
    }
}

extension NSColor {
    convenience init(rgb: UInt32) {
        self.init(
            srgbRed: CGFloat(rgb >> 16 & 0xFF) / 255, green: CGFloat(rgb >> 8 & 0xFF) / 255,
            blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }
}
