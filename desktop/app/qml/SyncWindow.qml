// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import app.nectarlink

// Eşzamanlı mod: the 2nd PC's screen in a small window at the top of this
// screen, always on top. The 1st PC's mouse is copied to the 2nd PC (see
// sync_mode.rs); a click in here goes to the 2nd PC alone. X (or Ctrl+F+G)
// ends the mode and closes this window.
Window {
    id: win
    required property string mirrorKey
    readonly property var info: {
        try {
            return JSON.parse(Mirror.windows).find(w => w.key === mirrorKey) || ({})
        } catch (e) {
            return ({})
        }
    }
    readonly property string phase: info.phase || ""
    readonly property real aspect: video.frameSize.width > 0
        ? video.frameSize.height / video.frameSize.width : 9 / 16
    readonly property int barHeight: 30

    visible: true
    width: 400
    height: Math.round(width * aspect) + barHeight
    x: Screen.virtualX + Math.round((Screen.width - width) / 2)
    y: Screen.virtualY + 8
    color: "black"
    title: qsTr("2. PC · Eşzamanlı mod")
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint

    // Closing it by any means ends the mode.
    onClosing: Mirror.stopSync()

    Rectangle {
        id: bar
        width: parent.width
        height: win.barHeight
        color: "#E8338E"
        Text {
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: closeButton.left
            elide: Text.ElideRight
            color: "white"
            font.pixelSize: 12
            font.bold: true
            text: qsTr("%1 · Eşzamanlı mod (Ctrl+F+G: kapat)").arg(win.info.name || qsTr("2. PC"))
        }
        // Moves the window by its bar.
        DragHandler {
            target: null
            onActiveChanged: if (active) win.startSystemMove()
        }
        Rectangle {
            id: closeButton
            anchors.right: parent.right
            width: win.barHeight
            height: parent.height
            color: closeArea.containsMouse ? "#B0125F" : "transparent"
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Eşzamanlı modu kapat")
            Text {
                anchors.centerIn: parent
                text: "\u2715"
                color: "white"
                font.pixelSize: 14
            }
            MouseArea {
                id: closeArea
                anchors.fill: parent
                hoverEnabled: true
                onClicked: Mirror.stopSync()
            }
        }
    }

    VideoView {
        id: video
        y: win.barHeight
        width: parent.width
        height: parent.height - win.barHeight
        stream: win.mirrorKey

        // Where on the 2nd PC's screen a point in the window is (0 to 1).
        function at(x, y) {
            const r = pictureRect()
            return { x: (x - r.x) / Math.max(1, r.width), y: (y - r.y) / Math.max(1, r.height),
                     inside: x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height }
        }

        MouseArea {
            id: pointer
            anchors.fill: parent
            hoverEnabled: true
            enabled: win.phase === "showing"
            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
            property bool down: false
            property double lastMove: 0

            function move(mouse, force) {
                const now = Date.now()
                if (!force && now - lastMove < 16) return null
                lastMove = now
                const p = video.at(mouse.x, mouse.y)
                if (!p.inside) return null
                Mirror.touch(win.mirrorKey, "move", p.x, p.y)
                return p
            }
            onPositionChanged: (mouse) => move(mouse, false)
            onPressed: (mouse) => {
                const p = video.at(mouse.x, mouse.y)
                if (!p.inside) return
                if (mouse.button === Qt.LeftButton) {
                    down = true
                    Mirror.touch(win.mirrorKey, "down", p.x, p.y)
                } else {
                    // Right and middle: the pointer goes there, then the click.
                    Mirror.touch(win.mirrorKey, "move", p.x, p.y)
                    Mirror.press(win.mirrorKey, mouse.button === Qt.RightButton ? "right_click" : "middle_click")
                }
            }
            onReleased: (mouse) => {
                if (!down || mouse.button !== Qt.LeftButton) return
                down = false
                const p = video.at(mouse.x, mouse.y)
                Mirror.touch(win.mirrorKey, "up", Math.max(0, Math.min(1, p.x)), Math.max(0, Math.min(1, p.y)))
            }
            onWheel: (wheel) => {
                const p = video.at(wheel.x, wheel.y)
                if (p.inside)
                    Mirror.scroll(win.mirrorKey, p.x, p.y, -wheel.angleDelta.x / 120, -wheel.angleDelta.y / 120)
            }
        }
    }

    // Until the 2nd PC's picture arrives (or when it says no).
    Rectangle {
        anchors.fill: video
        visible: win.phase !== "showing" || video.frameSize.width <= 0
        color: "#1b1b1f"
        Text {
            anchors.centerIn: parent
            width: parent.width - 24
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            color: "white"
            font.pixelSize: 13
            text: win.phase === "ended"
                ? (win.info.reason || qsTr("2. PC bağlı değil."))
                : qsTr("2. PC'nin onay vermesi bekleniyor…")
        }
    }
}
