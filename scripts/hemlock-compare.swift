#!/usr/bin/env swift
// Compare two *bundled* Haven releases, with one set of fixture files and a fresh
// state per launch. Build each checkout with scripts/bundle-macos.sh first.
//
// swiftc -O scripts/hemlock-compare.swift -o target/hemlock-compare
// target/hemlock-compare ../baseline/target/bundle/Haven.app target/bundle/Haven.app \
//   --out target/parity --paired-captures --settle-ms 1700
// target/hemlock-compare ../baseline/target/bundle/Haven.app target/bundle/Haven.app \
//   --out target/perf --metrics-only --views list,overflow --tabs 20 --warmups 1 --runs 7
//
// Timings span the launch request through discovery of the first on-screen
// window, including Launch Services. This includes scheduling delays.
// Sample RSS, physical footprint and total CPU time after the same delay.
// Paired captures start both apps together and omit performance samples.
// Exact pixel comparison includes alpha and live free-space text. A nonzero
// diff merits inspection, even if only the value on a drive has changed.
// Exit 0 for a successful run, 1 for pixel mismatches, 2 for harness errors.

import AppKit
import Foundation
import ImageIO

let help = """
Usage: hemlock-compare BASELINE.app [CANDIDATE.app] --out NEW_DIRECTORY
  [--views list,grid,columns,start,settings,narrow,overflow] [--metrics-only | --paired-captures]
  [--display 0] [--runs 1] [--warmups 0] [--tabs 20] [--extra-files 0] [--settle-ms 2000]
"""

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ message: String) { description = message }
}

struct Options {
    static let all = ["list", "grid", "columns", "start", "settings", "narrow", "overflow"]
    var apps: [URL] = []
    var views = all
    var captures = true, paired = false
    var display = 0, runs = 1, warmups = 0, tabs = 20, extraFiles = 0, settle = 2000
    let output: URL

    init(_ args: [String]) throws {
        var args = args.makeIterator()
        var destination: String?
        func value() throws -> String {
            guard let v = args.next() else { throw Failure(help) }
            return v
        }
        func number(_ range: ClosedRange<Int>) throws -> Int {
            guard let n = Int(try value()), range.contains(n) else { throw Failure(help) }
            return n
        }
        while let arg = args.next() {
            switch arg {
            case "--out": destination = try value()
            case "--views": views = try value().components(separatedBy: ",")
            case "--metrics-only": captures = false
            case "--paired-captures": paired = true
            case "--display": display = try number(0...255)
            case "--runs": runs = try number(1...100)
            case "--warmups": warmups = try number(0...20)
            case "--tabs": tabs = try number(1...100)
            case "--extra-files": extraFiles = try number(0...100_000)
            case "--settle-ms": settle = try number(100...30_000)
            default:
                guard !arg.hasPrefix("-"), arg.hasSuffix(".app") else { throw Failure(help) }
                let app = URL(fileURLWithPath: arg).standardizedFileURL.resolvingSymlinksInPath()
                guard Bundle(url: app)?.bundleIdentifier == "dev.haven.app",
                      FileManager.default.isExecutableFile(atPath: binary(app).path)
                else { throw Failure("Expected a bundled Haven.app at \(app.path)") }
                apps.append(app)
            }
        }
        guard let destination, (1...2).contains(apps.count),
              !paired || (captures && apps.count == 2 && warmups == 0),
              views.allSatisfy(Self.all.contains), Set(views).count == views.count
        else { throw Failure(help) }
        output = URL(fileURLWithPath: destination, isDirectory: true).standardizedFileURL
    }
}

func binary(_ app: URL) -> URL { app.appendingPathComponent("Contents/MacOS/haven") }

func makeDirectory(_ dir: URL) throws {
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
}

func writeJSON<T: Encodable>(_ item: T, to url: URL) throws {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
    try encoder.encode(item).write(to: url, options: .atomic)
}

// HOME also bounds Haven's Spotlight recents query. Never read the user's
// saved state, history, pins, or Desktop to prepare a fixture.
struct Fixture {
    let home: URL, folder: URL

    init(root: URL, extraFiles: Int) throws {
        home = root.appendingPathComponent("Home")
        folder = home.appendingPathComponent("Documents/Project")
        for name in ["Desktop", "Downloads", "Pictures", "Movies", "Music"] {
            try makeDirectory(home.appendingPathComponent(name))
        }
        for name in ["assets", "src", "docs"] { try makeDirectory(folder.appendingPathComponent(name)) }
        try Data("namespace sample\npub fn main() {}\n".utf8).write(to: folder.appendingPathComponent("src/main.blood"))
        try Data("A small text file\n".utf8).write(to: folder.appendingPathComponent("a.txt"))
        try Data(repeating: 9, count: 50_000).write(to: folder.appendingPathComponent("example.bin"))
        try Data("# Hello\n".utf8).write(to: folder.appendingPathComponent(
            "A long name with several words that should truncate in a narrow column.md"))
        // Generate a tiny thumbnail fixture without accessing the user’s photo library.
        let png = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 24, pixelsHigh: 24,
            bitsPerSample: 8, samplesPerPixel: 3, hasAlpha: false, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        let blue = NSColor(deviceRed: 0, green: 0.45, blue: 1, alpha: 1)
        let orange = NSColor(deviceRed: 1, green: 0.65, blue: 0, alpha: 1)
        for y in 0..<24 {
            for x in 0..<24 {
                png.setColor((x + y < 24) ? blue : orange, atX: x, y: y)
            }
        }
        try png.representation(using: .png, properties: [:])!.write(to: folder.appendingPathComponent("sample.png"))
        for i in 0..<extraFiles {
            try Data().write(to: folder.appendingPathComponent("file-\(i).txt"))
        }
        for url in try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil) {
            try FileManager.default.setAttributes([.modificationDate: Date(timeIntervalSince1970: 1_600_000_000)],
                                                  ofItemAtPath: url.path)
        }
    }

    func configure(_ dir: URL, _ view: String, _ tabs: Int) throws -> [String: String] {
        try makeDirectory(dir)
        let count = view == "overflow" ? tabs : 1
        let locations: [Any] = view == "start" ? [NSNull()] : Array(repeating: folder.path, count: count)
        let state: [String: Any] = [
            "default_view": ["grid": "Grid", "columns": "Columns"][view] ?? "List",
            "start_pins": ["assets", "docs", "src"].map { folder.appendingPathComponent($0).path },
            "history": [[folder.appendingPathComponent("a.txt").path, 1_600_000_000]],
            "session": ["tabs": locations, "active": count - 1],
        ]
        try JSONSerialization.data(withJSONObject: state).write(to: dir.appendingPathComponent("state.json"))
        return ["HOME": home.path, "HAVEN_CAPTURE": "1", "HAVEN_STATE_DIR": dir.path,
                "HAVEN_WINDOW_SIZE": ["narrow","overflow"].contains(view) ? "900x560" : "1240x780",
                "HAVEN_FONT_SMOOTHING": "1", "HAVEN_HIDE_SIDEBAR": "0",
                "HAVEN_OPEN_SETTINGS": view == "settings" ? "1" : "0"]
    }
}

func windowID(_ pid: pid_t, settings: Bool) -> Int? {
    guard let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID)
        as? [[String: Any]] else { return nil }
    for w in windows {
        guard w[kCGWindowOwnerPID as String] as? pid_t == pid,
              [0, 3].contains(w[kCGWindowLayer as String] as? Int ?? -1),
              let bounds = w[kCGWindowBounds as String] as? NSDictionary,
              let rect = CGRect(dictionaryRepresentation: bounds),
              rect.height >= 500, settings ? (500...600).contains(rect.width) : rect.width >= 900
        else { continue }
        return w[kCGWindowNumber as String] as? Int
    }
    return nil
}

// Capture resident size, physical footprint and process CPU together.
// The CPU counters in rusage_info_v2 use Mach absolute time units.
func usage(_ pid: pid_t) throws -> (resident: UInt64, footprint: UInt64, cpuMs: Double) {
    var info = rusage_info_v2()
    let status = withUnsafeMutablePointer(to: &info) { ptr in
        ptr.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
            proc_pid_rusage(pid, RUSAGE_INFO_V2, $0)
        }
    }
    var scale = mach_timebase_info_data_t()
    guard status == 0, mach_timebase_info(&scale) == KERN_SUCCESS, scale.denom != 0 else {
        throw Failure("Cannot read resource usage for PID \(pid)")
    }
    let ticks = Double(info.ri_user_time) + Double(info.ri_system_time)
    let ms = ticks * Double(scale.numer) / Double(scale.denom) / 1_000_000
    return (info.ri_resident_size, info.ri_phys_footprint, ms)
}

func capture(id: Int, to image: URL) throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    process.arguments = ["-x", "-o", "-l", String(id), image.path]
    try process.run()
    process.waitUntilExit()
    guard process.terminationStatus == 0, FileManager.default.fileExists(atPath: image.path)
    else { throw Failure("Window capture failed. Use --metrics-only if screen recording is unavailable.") }
}

struct Sample: Codable {
    let label: String, view: String, run: Int
    let launchToWindowMs: Double, residentBytes: UInt64, footprintBytes: UInt64, cpuMs: Double
}

// One pending launch per requested bundle. For exact image comparisons the
// two apps can start together so free-space labels sample the same disk state.
// Throughput and launch metrics always run sequentially.
final class Instance {
    let app: URL, existing: Set<pid_t>, start: TimeInterval
    var running: NSRunningApplication?, error: Error?
    var stopped = false

    init(_ app: URL, _ config: NSWorkspace.OpenConfiguration) {
        self.app = app
        existing = Set(NSRunningApplication.runningApplications(withBundleIdentifier: "dev.haven.app")
            .map { $0.processIdentifier })
        start = ProcessInfo.processInfo.systemUptime
        NSWorkspace.shared.openApplication(at: app, configuration: config) { instance, failure in
            DispatchQueue.main.async {
                if let instance, !self.existing.contains(instance.processIdentifier),
                   instance.executableURL?.resolvingSymlinksInPath().path == binary(app).path {
                    self.running = instance
                    if self.stopped { self.stop() }
                } else {
                    self.error = failure ?? Failure("Expected a new Haven instance from \(app.path)")
                }
            }
        }
    }

    func stop() {
        stopped = true
        guard let running, !running.isTerminated else { return }
        kill(running.processIdentifier, SIGTERM)
        let stop = ProcessInfo.processInfo.systemUptime + 3
        while !running.isTerminated && ProcessInfo.processInfo.systemUptime < stop {
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.01))
        }
        if !running.isTerminated { running.forceTerminate() }
    }

    func measure(_ label: String, _ view: String, _ run: Int, _ opts: Options, _ image: URL?) throws -> Sample {
        let deadline = start + 30
        while ProcessInfo.processInfo.systemUptime < deadline {
            if let error { throw error }
            if let running {
                guard !running.isTerminated else { throw Failure("Haven closed during \(view)") }
                let pid = running.processIdentifier
                if let id = windowID(pid, settings: view == "settings") {
                    let elapsed = (ProcessInfo.processInfo.systemUptime - start) * 1000
                    RunLoop.current.run(until: Date(timeIntervalSinceNow: Double(opts.settle) / 1000))
                    guard !running.isTerminated, windowID(pid, settings: view == "settings") == id
                    else { throw Failure("Haven closed or replaced its window during \(view)") }
                    let usage = try usage(pid)
                    if let image { try capture(id: id, to: image) }
                    return Sample(label: label, view: view, run: run, launchToWindowMs: elapsed,
                                  residentBytes: usage.resident, footprintBytes: usage.footprint, cpuMs: usage.cpuMs)
                }
            }
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.005))
        }
        throw Failure("No \(view) window from \(app.path)")
    }
}

func configuration(_ fixture: Fixture, _ view: String, _ opts: Options, _ root: URL) throws -> NSWorkspace.OpenConfiguration {
    let config = NSWorkspace.OpenConfiguration()
    config.createsNewApplicationInstance = true
    config.addsToRecentItems = false
    config.activates = false
    config.promptsUserIfNeeded = false
    var environment = try fixture.configure(root.appendingPathComponent(UUID().uuidString), view, opts.tabs)
    environment["HAVEN_DISPLAY"] = String(opts.display)
    config.environment = environment
    return config
}

struct Difference: Codable {
    let view: String, run: Int, width: Int, height: Int, changedPixels: Int
    let boundsXYWH: [Int]?
}

func pixels(_ url: URL) throws -> (Int, Int, [UInt32]) {
    guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else { throw Failure("Cannot decode \(url.lastPathComponent)") }
    let w = image.width, h = image.height
    var rgba = [UInt32](repeating: 0, count: w * h)
    try rgba.withUnsafeMutableBytes { bytes in
        guard let ctx = CGContext(data: bytes.baseAddress, width: w, height: h,
                                  bitsPerComponent: 8, bytesPerRow: w * 4,
                                  space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { throw Failure("Cannot create an RGBA comparison context") }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
    }
    guard Set(rgba.prefix(w * 100)).count > 16 else { throw Failure("Suspected blank capture at \(url.path)") }
    return (w, h, rgba)
}

func compare(_ left: URL, _ right: URL, _ view: String, _ run: Int) throws -> Difference {
    let (w, h, a) = try pixels(left)
    let (w2, h2, b) = try pixels(right)
    guard w == w2 && h == h2 else {
        throw Failure("\(view) changed size from \(w)×\(h) to \(w2)×\(h2)")
    }
    var changed = 0, x0 = w, y0 = h, x1 = 0, y1 = 0
    for index in a.indices where a[index] != b[index] {
        let x = index % w, y = index / w
        x0 = min(x0, x); x1 = max(x1, x)
        y0 = min(y0, y); y1 = max(y1, y)
        changed += 1
    }
    let bounds = changed > 0 ? [x0, y0, x1 - x0 + 1, y1 - y0 + 1] : nil
    return Difference(view: view, run: run, width: w, height: h, changedPixels: changed, boundsXYWH: bounds)
}

struct Median: Codable {
    let label: String, view: String, launchToWindowMs: Double, residentBytes: Double, footprintBytes: Double, cpuMs: Double
}

struct Report: Codable {
    let pairedCaptures: Bool
    let display: Int, backingScale: Double
    let runs: Int, warmups: Int, settleMs: Int, overflowTabs: Int, extraFiles: Int
    let executableBytes: [String: Int]
    var samples: [Sample] = []
    var differences: [Difference] = []
    var medians: [Median] = []
}

func median(_ values: [Double]) -> Double {
    let v = values.sorted()
    return (v[(v.count - 1) / 2] + v[v.count / 2]) / 2
}

func runComparison(_ opts: Options) throws -> Int32 {
    let screens = NSScreen.screens
    guard screens.indices.contains(opts.display) else { throw Failure("Selected display is unavailable") }
    let scale = screens[opts.display].backingScaleFactor
    let files = FileManager.default
    guard !files.fileExists(atPath: opts.output.path)
    else { throw Failure("Choose an unused output directory to avoid overwriting results") }
    try makeDirectory(opts.output.deletingLastPathComponent())
    try files.createDirectory(at: opts.output, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    let root = URL(fileURLWithPath: "/tmp").appendingPathComponent("haven-" + String(UUID().uuidString.prefix(12)))
    try files.createDirectory(at: root, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? files.removeItem(at: root) }
    let fixture = try Fixture(root: root, extraFiles: opts.extraFiles)
    let apps = Array(zip(["baseline", "candidate"], opts.apps))
    var sizes: [String: Int] = [:]
    for (label, app) in apps {
        let size = try binary(app).resourceValues(forKeys: [.fileSizeKey]).fileSize!
        sizes[label] = size
        print("\(label) executable \(size) bytes")
    }
    var report = Report(pairedCaptures: opts.paired, display: opts.display, backingScale: scale,
                        runs: opts.runs, warmups: opts.warmups, settleMs: opts.settle,
                        overflowTabs: opts.tabs, extraFiles: opts.extraFiles, executableBytes: sizes)
    let destination = opts.output.appendingPathComponent("report.json")
    for (index, view) in opts.views.enumerated() {
        for run in (1 - opts.warmups)...opts.runs {
            func image(_ label: String) -> URL { opts.output.appendingPathComponent("\(view)-\(run)-\(label).png") }
            // Alternate which implementation goes first to reduce order effects.
            let order = (index + run).isMultiple(of: 2) ? Array(apps.reversed()) : apps
            let groups = opts.paired ? [order] : order.map { [$0] }
            for group in groups {
                let configs = try group.map { _ in try configuration(fixture, view, opts, root) }
                let launches = zip(group, configs).map { Instance($0.0.1, $0.1) }
                defer { launches.forEach { $0.stop() } }
                for ((label, _), instance) in zip(group, launches) {
                    let capture = opts.captures && run > 0 ? image(label) : nil
                    let s = try autoreleasepool {
                        try instance.measure(label, view, run, opts, capture)
                    }
                    if opts.paired { continue }
                    if run > 0 { report.samples.append(s) }
                    print("\(view) \(label) \(run > 0 ? "run \(run)" : "warmup") " +
                          String(format: "%.1f ms, %.2f MiB RSS", s.launchToWindowMs, Double(s.residentBytes) / 1_048_576))
                    fflush(stdout)
                }
            }
            if opts.captures && run > 0 && apps.count == 2 {
                let diff = try compare(image("baseline"), image("candidate"), view, run)
                report.differences.append(diff)
                print("\(view) \(diff.changedPixels) of \(diff.width * diff.height) pixels changed")
            }
            try writeJSON(report, to: destination)
        }
        if opts.paired { fflush(stdout); continue }
        for (label, _) in apps {
            let samples = report.samples.filter { $0.label == label && $0.view == view }
            let summary = Median(label: label, view: view,
                                 launchToWindowMs: median(samples.map { $0.launchToWindowMs }),
                                 residentBytes: median(samples.map { Double($0.residentBytes) }),
                                 footprintBytes: median(samples.map { Double($0.footprintBytes) }),
                                 cpuMs: median(samples.map { $0.cpuMs }))
            report.medians.append(summary)
            print("\(view) \(label) median " + String(format: "%.1f ms, %.2f MiB RSS, %.2f MiB footprint, %.1f ms CPU",
                  summary.launchToWindowMs, summary.residentBytes / 1_048_576, summary.footprintBytes / 1_048_576, summary.cpuMs))
        }
        try writeJSON(report, to: destination)
    }
    print("Report saved to \(destination.path)")
    return report.differences.contains { $0.changedPixels != 0 } ? 1 : 0
}

if CommandLine.arguments.contains("--help") { print(help); exit(0) }
do {
    exit(try runComparison(Options(Array(CommandLine.arguments.dropFirst()))))
} catch {
    FileHandle.standardError.write(Data("error: \(error)\n".utf8))
    exit(2)
}
