#!/usr/bin/env swift
//
// make-dmg-background.swift
//
// Renders the branded Finder background for the Melon Discord macOS DMG.
// Outputs (next to this script, or into --out-dir):
//   dmg-background.png     660x420
//   dmg-background@2x.png  1320x840
//
// Built-in frameworks only: Foundation, CoreGraphics, CoreText, AppKit, ImageIO.
// Run from the repository root:
//   swift packaging/macos/make-dmg-background.swift
//

import AppKit
import CoreGraphics
import CoreText
import Foundation
import ImageIO

// MARK: - Geometry (logical, 1x points)

let baseWidth: CGFloat = 660
let baseHeight: CGFloat = 420

// Finder icon positions from build-dmg.sh: app at {180, 210}, Applications at {480, 210}.
let zones: [CGPoint] = [
	CGPoint(x: 180, y: 210),
	CGPoint(x: 480, y: 210),
]
let zoneRadius: CGFloat = 58
let arrowCenter = CGPoint(x: 330, y: 210)
let titleTopY: CGFloat = 52
let hintTopY: CGFloat = 345

// MARK: - Palette (Melon Night)

func srgb(_ hex: UInt32, alpha: CGFloat = 1) -> CGColor {
	let red = CGFloat((hex >> 16) & 0xFF) / 255
	let green = CGFloat((hex >> 8) & 0xFF) / 255
	let blue = CGFloat(hex & 0xFF) / 255
	return CGColor(srgbRed: red, green: green, blue: blue, alpha: alpha)
}

let backgroundTop = srgb(0x070A08)
let backgroundBottom = srgb(0x0C110C)
let borderColor = srgb(0x1C3B19)
let titleColor = srgb(0xECE8DD)
let zoneFill = srgb(0x121C13)
let zoneRing = srgb(0x8FD14F, alpha: 0.12)
let arrowShaft = srgb(0x4E8B32)
let arrowHead = srgb(0x8FD14F)
let hintColor = srgb(0x9AA694)

// MARK: - Drawing helpers

/// Draws text centred horizontally, with its visual centre at `centerTopY` measured from the top edge.
func drawCenteredText(
	_ text: String,
	centerTopY: CGFloat,
	size: CGFloat,
	weight: NSFont.Weight,
	color: CGColor,
	tracking: CGFloat = 0,
	in context: CGContext
) {
	let font = NSFont.systemFont(ofSize: size, weight: weight)
	var attributes: [NSAttributedString.Key: Any] = [
		.font: font,
		.foregroundColor: NSColor(cgColor: color) ?? NSColor.white,
	]
	if tracking != 0 {
		attributes[.kern] = tracking
	}
	let attributed = CFAttributedStringCreate(nil, text as CFString, attributes as CFDictionary)!
	let line = CTLineCreateWithAttributedString(attributed)

	var ascent: CGFloat = 0
	var descent: CGFloat = 0
	var leading: CGFloat = 0
	let width = CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, &leading))
	// The bitmap context has a bottom-left origin; convert the top-relative anchor and
	// shift by the glyph metrics so the line's visual centre lands on that anchor.
	let baseline = (baseHeight - centerTopY) - (ascent - descent) / 2
	context.textPosition = CGPoint(x: (baseWidth - width) / 2, y: baseline)
	CTLineDraw(line, context)
}

func drawBackground(in context: CGContext) {
	let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!
	let gradient = CGGradient(
		colorsSpace: colorSpace,
		colors: [backgroundTop, backgroundBottom] as CFArray,
		locations: [0, 1]
	)!
	context.saveGState()
	context.drawLinearGradient(
		gradient,
		start: CGPoint(x: 0, y: baseHeight),
		end: CGPoint(x: 0, y: 0),
		options: []
	)
	context.restoreGState()
}

func drawInsetBorder(in context: CGContext) {
	// Inset by half a point so a 1pt stroke lands on whole pixels (2 device pixels at 2x).
	let rect = CGRect(x: 0.5, y: 0.5, width: baseWidth - 1, height: baseHeight - 1)
	context.saveGState()
	context.setStrokeColor(borderColor)
	context.setLineWidth(1)
	context.stroke(rect)
	context.restoreGState()
}

func drawDropZones(in context: CGContext) {
	for point in zones {
		let circle = CGRect(
			x: point.x - zoneRadius,
			y: point.y - zoneRadius,
			width: zoneRadius * 2,
			height: zoneRadius * 2
		)
		context.saveGState()
		context.setFillColor(zoneFill)
		context.fillEllipse(in: circle)
		// Fixture the ring to the pixel grid so it stays thin instead of smearing.
		context.setStrokeColor(zoneRing)
		context.setLineWidth(1)
		context.strokeEllipse(in: circle.insetBy(dx: 0.5, dy: 0.5))
		context.restoreGState()
	}
}

func drawArrow(in context: CGContext) {
	let shaftStart = CGPoint(x: 309, y: arrowCenter.y)
	let shaftEnd = CGPoint(x: 348, y: arrowCenter.y)
	let tip = CGPoint(x: arrowCenter.x + 20, y: arrowCenter.y)
	let upper = CGPoint(x: tip.x - 9, y: arrowCenter.y + 9)
	let lower = CGPoint(x: tip.x - 9, y: arrowCenter.y - 9)

	context.saveGState()
	context.setLineCap(.round)
	context.setLineJoin(.round)
	context.setLineWidth(2.5)

	context.setStrokeColor(arrowShaft)
	context.move(to: shaftStart)
	context.addLine(to: shaftEnd)
	context.strokePath()

	context.setStrokeColor(arrowHead)
	context.move(to: upper)
	context.addLine(to: tip)
	context.addLine(to: lower)
	context.strokePath()
	context.restoreGState()
}

// MARK: - Render

func render(scale: CGFloat, to url: URL) -> Bool {
	let pixelWidth = Int(baseWidth * scale)
	let pixelHeight = Int(baseHeight * scale)
	let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!
	guard let context = CGContext(
		data: nil,
		width: pixelWidth,
		height: pixelHeight,
		bitsPerComponent: 8,
		bytesPerRow: 0,
		space: colorSpace,
		bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
	) else {
		FileHandle.standardError.write(Data("error: could not create \(pixelWidth)x\(pixelHeight) bitmap context\n".utf8))
		return false
	}

	context.scaleBy(x: scale, y: scale)
	context.setShouldAntialias(true)
	context.setAllowsAntialiasing(true)

	drawBackground(in: context)
	drawInsetBorder(in: context)
	drawDropZones(in: context)

	drawCenteredText(
		"Melon Discord",
		centerTopY: titleTopY,
		size: 22,
		weight: .semibold,
		color: titleColor,
		tracking: 0.2,
		in: context
	)
	drawArrow(in: context)
	drawCenteredText(
		"Drag Melon Discord into Applications",
		centerTopY: hintTopY,
		size: 12.5,
		weight: .regular,
		color: hintColor,
		in: context
	)

	guard let image = context.makeImage() else {
		FileHandle.standardError.write(Data("error: could not snapshot the rendered context\n".utf8))
		return false
	}
	guard let destination = CGImageDestinationCreateWithURL(
		url as CFURL,
		"public.png" as CFString,
		1,
		nil
	) else {
		FileHandle.standardError.write(Data("error: could not open \(url.path) for writing\n".utf8))
		return false
	}
	CGImageDestinationAddImage(destination, image, nil)
	guard CGImageDestinationFinalize(destination) else {
		FileHandle.standardError.write(Data("error: could not finish \(url.path)\n".utf8))
		return false
	}
	print("wrote \(url.path) (\(pixelWidth)x\(pixelHeight))")
	return true
}

// MARK: - Entry point

func absoluteScriptDirectory() -> URL {
	if let argument = CommandLine.arguments.first, !argument.isEmpty {
		let expanded = (argument as NSString).expandingTildeInPath
		let candidate: URL
		if expanded.hasPrefix("/") {
			candidate = URL(fileURLWithPath: expanded)
		} else {
			candidate = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
				.appendingPathComponent(expanded)
		}
		return candidate.deletingLastPathComponent()
	}
	return URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
}

var outputDirectory = absoluteScriptDirectory()
var arguments = Array(CommandLine.arguments.dropFirst())
while let flag = arguments.first {
	switch flag {
	case "--out-dir":
		guard arguments.count >= 2 else {
			FileHandle.standardError.write(Data("error: --out-dir needs a value\n".utf8))
			exit(2)
		}
		outputDirectory = URL(fileURLWithPath: (arguments[1] as NSString).expandingTildeInPath)
		arguments.removeFirst(2)
	case "-h", "--help":
		print("usage: swift make-dmg-background.swift [--out-dir DIR]")
		exit(0)
	default:
		FileHandle.standardError.write(Data("error: unknown argument \(flag)\n".utf8))
		exit(2)
	}
}

do {
	try FileManager.default.createDirectory(at: outputDirectory, withIntermediateDirectories: true)
} catch {
	FileHandle.standardError.write(Data("error: could not create \(outputDirectory.path): \(error)\n".utf8))
	exit(1)
}

let rendered1x = render(scale: 1, to: outputDirectory.appendingPathComponent("dmg-background.png"))
let rendered2x = render(scale: 2, to: outputDirectory.appendingPathComponent("dmg-background@2x.png"))
exit(rendered1x && rendered2x ? 0 : 1)
