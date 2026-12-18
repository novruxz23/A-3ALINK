// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Dialogs
import QtQuick.Shapes
import app.nectarlink

// The installer's and the uninstaller's window (src/setup.rs): the pink
// Hello Kitty picture, with the Install button, the shortcut tick, the folder
// and "What this installs" laid over it. One window, three moments: welcome,
// working, done. Anything but a fresh install's welcome (update, repair,
// uninstall, progress, errors) is written on a pink card over the picture.
NativeWindow {
    id: window

    readonly property bool removing: Setup.mode === "remove"
    readonly property string phase: Setup.phase
    readonly property string action: removing ? "remove"
        : Setup.kind === "update" ? "update"
        : Setup.kind === "reinstall" ? "reinstall"
        : "install"
    // The picture as it is: a first install, waiting for the button.
    readonly property bool plain: phase === "welcome" && action === "install" && Setup.kind !== "older"

    readonly property string appName: "A<3A Link"
    readonly property color pink: "#C2186F"
    readonly property color pinkButton: "#E8338E"
    readonly property color pinkSoft: "#FFE3F1"
    readonly property real k: width / 1402

    readonly property string captionIconFont: Qt.fontFamilies().indexOf("Segoe Fluent Icons") >= 0
        ? "Segoe Fluent Icons" : "Segoe MDL2 Assets"

    width: 700
    height: 560
    minimumWidth: width
    maximumWidth: width
    minimumHeight: height
    maximumHeight: height
    visible: true
    title: removing ? qsTr("Uninstall %1").arg(appName) : qsTr("%1 Setup").arg(appName)
    color: "#FFC8E2"
    backdrop: false
    darkFrame: false
    captionHeight: 48

    // Closing is ignored while setup works; otherwise it ends the program.
    onCloseRequested: {
        if (window.phase === "working")
            return
        Setup.finish()
        Qt.quit()
    }

    FolderDialog {
        id: dirPicker
        title: qsTr("Install %1 in").arg(window.appName)
        onAccepted: Setup.chooseDir(selectedFolder.toString())
    }

    function primary() {
        if (window.phase === "welcome" || window.phase === "failed")
            Setup.start()
        else if (window.phase === "done") {
            if (!window.removing)
                Setup.openApp()
            window.close()
        }
    }

    component PinkButton: Rectangle {
        id: btn
        property alias label: caption.text
        property bool quiet: false
        signal clicked
        implicitWidth: Math.max(150, caption.implicitWidth + 48)
        implicitHeight: 44
        radius: height / 2
        gradient: Gradient {
            GradientStop { position: 0; color: btn.quiet ? "#FFF2F8" : "#FF7BB8" }
            GradientStop { position: 1; color: btn.quiet ? "#FFD3E8" : "#E8338E" }
        }
        border.width: 2
        border.color: btn.quiet ? "#F25C9E" : "#FFFFFF"
        opacity: area.containsMouse ? 0.92 : 1
        Accessible.role: Accessible.Button
        Accessible.name: caption.text
        Accessible.onPressAction: btn.clicked()
        Text {
            id: caption
            anchors.centerIn: parent
            font.pixelSize: 17
            font.bold: true
            color: btn.quiet ? window.pink : "#FFFFFF"
        }
        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: btn.clicked()
        }
    }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (disclosure.open)
                disclosure.open = false
            else if (window.phase !== "working")
                window.close()
        }
        Keys.onReturnPressed: if (!disclosure.open && window.phase !== "working") window.primary()
        Keys.onEnterPressed: if (!disclosure.open && window.phase !== "working") window.primary()

        Image {
            anchors.fill: parent
            source: "qrc:/setup/setup-bg.jpg"
            fillMode: Image.Stretch
            smooth: true
            asynchronous: false
        }

        // There is no title bar, so the window moves from anywhere that
        // isn't a button or a link.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            onPressed: window.startSystemMove()
        }

        // The X in the picture's corner.
        Item {
            id: closeButton
            x: 1296 * window.k
            y: 6 * window.k
            width: 90 * window.k
            height: 90 * window.k
            visible: window.phase !== "working"
            Component.onCompleted: window.addCaptionHole(closeButton)
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close")
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: window.close()
            }
        }

        // ---- A first install, as the picture shows it ----
        Item {
            id: plainLayer
            anchors.fill: parent
            visible: window.plain && !disclosure.open

            // The Install button.
            MouseArea {
                x: 465 * window.k; y: 610 * window.k
                width: 485 * window.k; height: 135 * window.k
                cursorShape: Qt.PointingHandCursor
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Install")
                Accessible.onPressAction: window.primary()
                onClicked: window.primary()
            }

            // The desktop shortcut tick (the picture's own tick is wiped out).
            Rectangle {
                x: 507 * window.k; y: 786 * window.k
                width: 52 * window.k; height: 52 * window.k
                radius: 12 * window.k
                color: Setup.desktopShortcut ? window.pinkButton : window.pinkSoft
                border.width: Math.max(2, 3 * window.k)
                border.color: window.pinkButton
                Shape {
                    anchors.fill: parent
                    visible: Setup.desktopShortcut
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: "#FFFFFF"
                        strokeWidth: Math.max(3, 6 * window.k)
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        joinStyle: ShapePath.RoundJoin
                        startX: parent.width * 0.24
                        startY: parent.height * 0.54
                        PathLine { x: parent.width * 0.43; y: parent.height * 0.72 }
                        PathLine { x: parent.width * 0.77; y: parent.height * 0.30 }
                    }
                }
            }
            MouseArea {
                x: 500 * window.k; y: 776 * window.k
                width: 405 * window.k; height: 72 * window.k
                cursorShape: Qt.PointingHandCursor
                Accessible.role: Accessible.CheckBox
                Accessible.name: qsTr("Add a desktop shortcut")
                Accessible.checked: Setup.desktopShortcut
                Accessible.onToggleAction: Setup.desktopShortcut = !Setup.desktopShortcut
                Accessible.onPressAction: Setup.desktopShortcut = !Setup.desktopShortcut
                onClicked: Setup.desktopShortcut = !Setup.desktopShortcut
            }

            // Where it goes, and Change.
            Row {
                id: placeRow
                visible: Setup.installDir.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                y: 884 * window.k - height / 2
                spacing: 14 * window.k
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, 560 * window.k)
                    elide: Text.ElideMiddle
                    text: qsTr("Installs in %1").arg(Setup.installDir)
                    font.pixelSize: 30 * window.k
                    color: window.pink
                }
                Text {
                    visible: Setup.canChooseDir
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Change")
                    font.pixelSize: 30 * window.k
                    font.bold: true
                    font.underline: true
                    color: "#E8007C"
                    Accessible.role: Accessible.Link
                    Accessible.name: qsTr("Change the install folder")
                    Accessible.onPressAction: dirPicker.open()
                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -6
                        cursorShape: Qt.PointingHandCursor
                        onClicked: dirPicker.open()
                    }
                }
            }
            Text {
                visible: placeRow.visible && Setup.dirNote.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                y: 1004 * window.k
                width: 640 * window.k
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 24 * window.k
                color: Setup.dirRefused ? "#B3261E" : window.pink
                text: Setup.dirNote
            }
            Text {
                visible: Setup.message.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                y: 1040 * window.k
                width: 640 * window.k
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 24 * window.k
                color: "#B3261E"
                text: Setup.message
            }

            // What this installs.
            MouseArea {
                x: 570 * window.k; y: 938 * window.k
                width: 262 * window.k; height: 52 * window.k
                cursorShape: Qt.PointingHandCursor
                Accessible.role: Accessible.Link
                Accessible.name: qsTr("What this installs")
                Accessible.onPressAction: disclosure.open = true
                onClicked: disclosure.open = true
            }
        }

        // ---- Everything else: a pink card over the picture ----
        Rectangle {
            id: card
            visible: !window.plain
            x: 70 * window.k * 1.0
            y: 400 * window.k
            width: parent.width - 2 * x
            height: parent.height - y - 36 * window.k
            radius: 28
            color: "#FFEAF4"
            opacity: 0.97
            border.width: 3
            border.color: "#F25C9E"
        }
        Column {
            visible: !window.plain
            anchors.fill: card
            anchors.margins: 22
            spacing: 10

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 24
                font.bold: true
                color: window.pink
                text: window.phase === "failed"
                    ? (window.removing ? qsTr("Couldn't uninstall %1").arg(window.appName) : qsTr("Setup couldn't finish"))
                    : window.phase === "working"
                    ? (window.action === "remove" ? qsTr("Uninstalling %1").arg(window.appName)
                       : window.action === "update" ? qsTr("Updating %1").arg(window.appName)
                       : qsTr("Installing %1").arg(window.appName))
                    : window.phase === "done"
                    ? (window.removing ? qsTr("%1 is uninstalled").arg(window.appName) : qsTr("%1 is ready").arg(window.appName))
                    : window.removing ? qsTr("Uninstall %1?").arg(window.appName)
                    : window.action === "update" ? qsTr("Update %1").arg(window.appName)
                    : window.action === "reinstall" ? qsTr("Reinstall %1").arg(window.appName)
                    : qsTr("Install %1").arg(window.appName)
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 15
                color: window.phase === "failed" ? "#B3261E" : window.pink
                text: window.phase === "failed" ? Setup.message
                    : window.phase === "working" ? Setup.step
                    : window.phase === "done"
                    ? (window.removing
                       ? qsTr("Your received files are still in %1. Thanks for giving it a try.").arg("Downloads\\Nectarlink")
                       : qsTr("Open it, then pair your phone or another PC."))
                    : window.removing
                    ? qsTr("Sorry to see you go. This uninstalls %1 and deletes its settings and pairings on this PC. Files you received stay in %2.").arg(window.appName).arg("Downloads\\Nectarlink")
                    : Setup.kind === "update"
                    ? qsTr("Update from %1 to %2. Your settings and pairings stay as they are.").arg(Setup.installedVersion).arg(Setup.version)
                    : Setup.kind === "reinstall"
                    ? qsTr("Version %1 is already installed. Install it again to repair it.").arg(Setup.version)
                    : qsTr("This PC has a newer version (%1). Installing %2 replaces it.").arg(Setup.installedVersion).arg(Setup.version)
            }
            Item {
                visible: window.phase === "working"
                width: parent.width
                height: 14
                Rectangle {
                    anchors.fill: parent
                    radius: 7
                    color: "#FFD3E8"
                    border.width: 1
                    border.color: "#F25C9E"
                }
                Rectangle {
                    width: Math.max(14, parent.width * Setup.progress)
                    height: parent.height
                    radius: 7
                    color: window.pinkButton
                }
                Accessible.role: Accessible.ProgressBar
                Accessible.name: Setup.step
            }
            Item { width: 1; height: 6 }
            Row {
                visible: window.phase !== "working"
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                PinkButton {
                    label: window.phase === "failed" ? qsTr("Try again")
                        : window.phase === "done" ? (window.removing ? qsTr("Close") : qsTr("Open %1").arg(window.appName))
                        : window.action === "remove" ? qsTr("Uninstall")
                        : window.action === "update" ? qsTr("Update")
                        : window.action === "reinstall" ? qsTr("Reinstall")
                        : qsTr("Install")
                    onClicked: window.primary()
                }
                PinkButton {
                    visible: (window.removing || window.phase === "failed" || window.phase === "done") && !(window.phase === "done" && window.removing)
                    quiet: true
                    label: window.removing && window.phase !== "failed" && window.phase !== "done" ? qsTr("Keep %1").arg(window.appName) : qsTr("Close")
                    onClicked: window.close()
                }
            }
            Row {
                visible: window.phase === "welcome" && !window.removing && Setup.installDir.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 10
                Text {
                    width: Math.min(implicitWidth, 330)
                    elide: Text.ElideMiddle
                    font.pixelSize: 14
                    color: window.pink
                    text: qsTr("Installs in %1").arg(Setup.installDir)
                }
                Text {
                    visible: Setup.canChooseDir
                    font.pixelSize: 14
                    font.bold: true
                    font.underline: true
                    color: "#E8007C"
                    text: qsTr("Change")
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: dirPicker.open()
                    }
                }
            }
        }

        // ---- What this installs ----
        Item {
            id: disclosure
            property bool open: false
            anchors.fill: parent
            visible: open
            z: 50
            Rectangle { anchors.fill: parent; color: "#80C2186F" }
            MouseArea { anchors.fill: parent; onClicked: disclosure.open = false }
            Rectangle {
                anchors.centerIn: parent
                width: parent.width - 80
                height: Math.min(parent.height - 80, disclosureBody.implicitHeight + 120)
                radius: 28
                color: "#FFEAF4"
                border.width: 3
                border.color: "#F25C9E"
                MouseArea { anchors.fill: parent }
                Column {
                    anchors.fill: parent
                    anchors.margins: 26
                    spacing: 14
                    Text {
                        width: parent.width
                        text: qsTr("What this installs")
                        font.pixelSize: 22
                        font.bold: true
                        color: window.pink
                    }
                    Text {
                        id: disclosureBody
                        width: parent.width
                        wrapMode: Text.WordWrap
                        textFormat: Text.StyledText
                        font.pixelSize: 15
                        color: window.pink
                        text: qsTr("%1 goes into Program Files, or the folder you choose, for everyone on this PC. Setup also:").arg(window.appName)
                            + "<br>&#8226; " + qsTr("allows it through Windows Firewall on private networks, so your phone can connect")
                            + "<br>&#8226; " + qsTr("adds a Start menu shortcut, and a desktop one if you leave that ticked, and starts it with Windows (turn this off in Settings)")
                            + "<br>&#8226; " + qsTr("adds it to the Windows Share sheet")
                            + "<br><br>" + qsTr("Your phone and PC only talk to each other.")
                    }
                    PinkButton {
                        label: qsTr("Close")
                        onClicked: disclosure.open = false
                    }
                }
            }
        }
    }
}
