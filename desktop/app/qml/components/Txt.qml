// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.nectarlink

// Text in one of the design's type roles: displayLarge, displaySmall,
// headline, title, body, bodySmall, label, caption, code.
Text {
    id: txt
    property string role: "body"
    // Secondary text uses the variant color.
    property bool muted: false

    readonly property var spec: Theme.typography[role] || Theme.typography.body
    readonly property bool isDisplay: role === "displayLarge" || role === "displaySmall" || role === "headline"
    // Graphite labels are mono, uppercase and tracked (docs/design/README.md).
    readonly property bool graphiteLabel: Theme.graphite && (role === "label" || role === "caption")

    // Pixel size; set this (not font.pixelSize) to resize, so the role's
    // tracking scales with it.
    property real size: Math.round(graphiteLabel ? Theme.labelStyle.size : spec.size)
    // Set this (not font.weight) to change the weight: Figtree is a variable
    // font, and its weight axis is set to match, so in-between weights such
    // as 650 render exactly instead of snapping to a named style.
    // Fluent follows Windows' type ramp: semibold titles, regular text.
    property int weight: graphiteLabel ? Theme.labelStyle.weight
        : (isDisplay && Theme.graphite ? 400
            : (Theme.fluent ? (spec.weight >= 600 ? 600 : 400) : spec.weight))

    readonly property string family: role === "code" || graphiteLabel
        ? Theme.fontMono : (isDisplay ? Theme.fontDisplay : Theme.fontUi)

    // Edit mode (EditMode.qml): a text the user renamed is drawn by a copy
    // beside this one, and this one is hidden; a click on a text in edit
    // mode renames it. Set `editable: false` for texts that must stay as they are.
    property bool editable: true
    readonly property bool renamed: editable && EditMode.isRenamed(txt.text)
    opacity: renamed ? 0 : 1

    color: muted ? Theme.surfaceContentVariant : Theme.surfaceContent
    font.family: family
    font.pixelSize: Math.max(1, Math.round(size))
    font.weight: weight
    font.variableAxes: family === Theme.fontUi ? { "wght": weight } : {}
    font.letterSpacing: Theme.fluent ? 0 : (graphiteLabel ? Theme.labelStyle.tracking : spec.tracking) * size
    font.capitalization: graphiteLabel ? Font.AllUppercase : Font.MixedCase
    // Token line heights are CSS-style (a multiple of the font size), not
    // a multiple of the font's own line spacing.
    lineHeight: Math.round(Math.max(1, Math.round(size)) * spec.lineHeight)
    lineHeightMode: Text.FixedHeight
    verticalAlignment: Text.AlignVCenter
    textFormat: Text.PlainText
    elide: Text.ElideRight

    Loader {
        active: txt.renamed
        parent: txt.parent
        sourceComponent: Text {
            x: txt.x
            y: txt.y
            z: txt.z
            width: txt.width
            height: txt.height
            text: EditMode.textFor(txt.text)
            color: txt.color
            font: txt.font
            elide: txt.elide
            wrapMode: txt.wrapMode
            maximumLineCount: txt.maximumLineCount
            horizontalAlignment: txt.horizontalAlignment
            verticalAlignment: txt.verticalAlignment
            lineHeight: txt.lineHeight
            lineHeightMode: txt.lineHeightMode
            textFormat: Text.PlainText
        }
    }
    Loader {
        anchors.fill: parent
        active: txt.editable && EditMode.active
        sourceComponent: MouseArea {
            hoverEnabled: true
            cursorShape: Qt.IBeamCursor
            onClicked: EditMode.beginEdit(txt.text)
            Rectangle {
                anchors.fill: parent
                anchors.margins: -2
                color: "transparent"
                radius: 3
                border.width: parent.containsMouse ? 2 : 1
                border.color: Theme.primary
                opacity: parent.containsMouse ? 0.9 : 0.35
            }
        }
    }
}
