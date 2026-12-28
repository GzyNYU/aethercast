import SwiftUI
import WidgetKit

// Shared App Group snapshot written by AetherCast (see docs/IOS_WIDGET_GUIDE.md).
struct AetherCastSnapshot: Codable, TimelineEntry {
    let date: Date
    let cityName: String
    let tempC: Double
    let p10C: Double
    let p90C: Double
    let condition: String
    let consensusPct: Int
    let precipProbPct: Int
    let wbgtC: Double
    let metarDeltaC: Double?
    let updatedAtEpoch: Int64

    static let placeholder = AetherCastSnapshot(
        date: Date(),
        cityName: "London",
        tempC: 11.4,
        p10C: 10.1,
        p90C: 12.8,
        condition: "Partly Cloudy",
        consensusPct: 88,
        precipProbPct: 20,
        wbgtC: 9.8,
        metarDeltaC: -0.4,
        updatedAtEpoch: Int64(Date().timeIntervalSince1970)
    )
}

struct AetherCastProvider: TimelineProvider {
    private let appGroupID = "group.com.aethercast.weathervisualizer"

    func placeholder(in context: Context) -> AetherCastSnapshot { .placeholder }

    func getSnapshot(in context: Context, completion: @escaping (AetherCastSnapshot) -> Void) {
        completion(loadLatestSnapshot() ?? .placeholder)
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<AetherCastSnapshot>) -> Void) {
        let entry = loadLatestSnapshot() ?? .placeholder
        let nextUpdate = Calendar.current.date(byAdding: .minute, value: 30, to: Date()) ?? Date()
        completion(Timeline(entries: [entry], policy: .after(nextUpdate)))
    }

    private func loadLatestSnapshot() -> AetherCastSnapshot? {
        guard let dir = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroupID) else {
            return nil
        }
        let url = dir.appendingPathComponent("widget_snapshot.json")
        guard let data = try? Data(contentsOf: url) else { return nil }
        return try? JSONDecoder().decode(AetherCastSnapshot.self, from: data)
    }
}

struct AetherCastWidgetEntryView: View {
    @Environment(\.widgetFamily) private var family
    var entry: AetherCastProvider.Entry

    var body: some View {
        switch family {
        case .accessoryInline:
            Text("\(entry.cityName) \(String(format: "%.0f°", entry.tempC)) · \(entry.consensusPct)%")
        case .accessoryCircular:
            Gauge(value: Double(entry.consensusPct), in: 0...100) {
                Text("°")
            } currentValueLabel: {
                Text(String(format: "%.0f°", entry.tempC))
            }
            .gaugeStyle(.accessoryCircular)
        case .accessoryRectangular:
            VStack(alignment: .leading, spacing: 2) {
                Text("\(entry.cityName) · \(entry.condition)").font(.caption2).bold()
                Text(String(format: "%.1f°C (P10–90 %.0f–%.0f°)", entry.tempC, entry.p10C, entry.p90C))
                    .font(.caption2)
                Text("Consensus \(entry.consensusPct)% · Rain \(entry.precipProbPct)%")
                    .font(.caption2)
            }
        default:
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text(entry.cityName).font(.headline)
                    Spacer()
                    Text("\(entry.consensusPct)%")
                        .font(.caption2.bold())
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.cyan.opacity(0.2))
                        .clipShape(Capsule())
                }
                Text(String(format: "%.1f°C", entry.tempC))
                    .font(.system(size: 32, weight: .bold, design: .rounded))
                Text("\(entry.condition) · Rain \(entry.precipProbPct)%")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                if family == .systemMedium {
                    let metarPart = entry.metarDeltaC.map { String(format: " · METAR %+.1f°", $0) } ?? ""
                    Text(String(format: "P10–P90: %.1f° – %.1f°C · WBGT %.1f°C%@", entry.p10C, entry.p90C, entry.wbgtC, metarPart))
                        .font(.caption2)
                        .foregroundStyle(.cyan)
                }
            }
            .padding()
        }
    }
}

@main
struct AetherCastWidget: Widget {
    let kind = "AetherCastWidget"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: AetherCastProvider()) { entry in
            AetherCastWidgetEntryView(entry: entry)
                .containerBackground(Color(red: 0.03, green: 0.05, blue: 0.10), for: .widget)
        }
        .configurationDisplayName("AetherCast Consensus")
        .description("Multi-source fused forecast with P10–P90 CQR uncertainty band and model agreement.")
        .supportedFamilies([.systemSmall, .systemMedium, .accessoryRectangular, .accessoryCircular, .accessoryInline])
    }
}
