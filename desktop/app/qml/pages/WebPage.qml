// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.nectarlink

// Web: asks for an address (or a search), then shows the site in the app's
// browser view. This is the only place the app has a web view; the view
// itself is :/web/WebView.qml, loaded only when this build has the engine.
// The page's own ad blocker (Settings › Web) works in that view.
Item {
    id: page
    property bool active: false
    // Set by the main window: an address to open when the page appears.
    property string startUrl: ""
    // The last address shown, for the main window to keep.
    signal navigated(string address)

    readonly property bool engine: WebInfo.available()
    property bool browsing: false
    property bool failed: false
    property string pendingUrl: ""
    property string currentAddress: ""
    property int blocked: 0

    readonly property var sites: {
        try { return JSON.parse(Preferences.webSites) } catch (e) { return [] }
    }
    readonly property bool loading: view.item ? view.item.loading : false
    readonly property int progress: view.item ? view.item.progress : 0
    readonly property bool canGoBack: view.item ? view.item.canGoBack : false
    readonly property bool canGoForward: view.item ? view.item.canGoForward : false
    readonly property bool fullScreen: view.item ? view.item.fullScreen : false

    // What to open for what was typed: an address as it is, a bare domain over
    // https, anything else a search.
    function normalize(text) {
        const t = text.trim()
        if (t.length === 0) return ""
        if (/^[a-z][a-z0-9+.-]*:\/\//i.test(t)) return t
        if (/^(localhost|\d{1,3}(\.\d{1,3}){3})(:\d+)?([\/?#].*)?$/i.test(t)) return "http://" + t
        if (!/\s/.test(t) && /^[^\s\/]+\.[a-z]{2,}([:\/?#].*)?$/i.test(t)) return "https://" + t
        return "https://www.google.com/search?q=" + encodeURIComponent(t)
    }

    function hostOf(address) {
        const m = /^[a-z][a-z0-9+.-]*:\/\/([^\/?#]+)/i.exec(address)
        return m ? m[1].toLowerCase().replace(/^www\./, "") : address
    }

    function go(text) {
        const target = normalize(text)
        if (target.length === 0 || !engine) return
        // The ad blocker goes on the engine's profile before the view exists.
        WebInfo.attach()
        failed = false
        pendingUrl = target
        browsing = true
        if (view.item) view.item.load(target)
        page.forceActiveFocus()
    }

    function close() {
        browsing = false
        pendingUrl = ""
        currentAddress = ""
        page.navigated("")
        addr.text = ""
        addr.forceActiveFocus()
    }

    function savedIndex() {
        const h = hostOf(currentAddress)
        for (let i = 0; i < sites.length; i++)
            if (hostOf(sites[i].url) === h) return i
        return -1
    }

    function toggleSaved() {
        if (currentAddress.length === 0) return
        const list = sites.slice()
        const i = savedIndex()
        if (i >= 0) {
            list.splice(i, 1)
        } else {
            const host = hostOf(currentAddress)
            const m = /^([a-z][a-z0-9+.-]*:\/\/[^\/?#]+)/i.exec(currentAddress)
            const label = host.split(".")[0]
            list.push({ name: label.charAt(0).toUpperCase() + label.slice(1), url: m ? m[1] + "/" : currentAddress })
        }
        Preferences.webSites = JSON.stringify(list)
    }

    onStartUrlChanged: if (startUrl.length > 0) go(startUrl)
    onActiveChanged: if (active && !browsing) addr.forceActiveFocus()

    Shortcut {
        sequence: "Ctrl+L"
        enabled: page.active
        onActivated: { addr.forceActiveFocus(); addr.selectAll() }
    }
    Shortcut {
        sequence: "Alt+Left"
        enabled: page.active && page.canGoBack
        onActivated: view.item.back()
    }
    Shortcut {
        sequence: "F5"
        enabled: page.active && page.browsing
        onActivated: view.item.reload()
    }

    Timer {
        interval: 1500
        repeat: true
        running: page.active && page.browsing
        onTriggered: page.blocked = WebInfo.blocked()
    }

    Item {
        id: content
        anchors.fill: parent
        anchors.leftMargin: page.fullScreen ? 0 : Theme.contentPadding
        anchors.rightMargin: page.fullScreen ? 0 : Theme.contentPadding
        anchors.topMargin: page.fullScreen ? 0 : 8
        anchors.bottomMargin: page.fullScreen ? 0 : Theme.contentPadding

        // ---- Address bar ----
        Row {
            id: toolbar
            visible: !page.fullScreen
            width: parent.width
            height: visible ? 40 : 0
            spacing: 6

            IconButton {
                visible: page.browsing
                anchors.verticalCenter: parent.verticalCenter
                iconPath: Icons.back
                label: qsTr("Back")
                enabled: page.canGoBack
                onClicked: view.item.back()
            }
            IconButton {
                visible: page.browsing
                anchors.verticalCenter: parent.verticalCenter
                iconPath: Icons.chevronRight
                label: qsTr("Forward")
                enabled: page.canGoForward
                onClicked: view.item.forward()
            }
            IconButton {
                visible: page.browsing
                anchors.verticalCenter: parent.verticalCenter
                iconPath: page.loading ? Icons.close : Icons.refresh
                label: page.loading ? qsTr("Stop") : qsTr("Reload")
                onClicked: page.loading ? view.item.stop() : view.item.reload()
            }

            Rectangle {
                id: pill
                // Room the buttons around the bar take (each 34 wide, 6 apart).
                readonly property real taken: (page.browsing ? 3 * 40 : 0)
                                              + (starBtn.visible ? 40 : 0)
                                              + (shieldBtn.visible ? 40 : 0)
                                              + (closeBtn.visible ? 40 : 0)
                width: Math.max(120, parent.width - taken)
                height: parent.height
                radius: Theme.graphite ? Theme.radiusSm : height / 2
                color: Theme.graphite ? "transparent" : Theme.surfaceContainerHighest
                border.width: addr.activeFocus ? 2 : (Theme.graphite ? 1 : 0)
                border.color: addr.activeFocus ? Theme.primary : Theme.outlineVariant
                Icon {
                    id: pillIcon
                    anchors.left: parent.left
                    anchors.leftMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    width: 18; height: 18
                    path: page.browsing && page.currentAddress.indexOf("https://") === 0 ? Icons.shield : Icons.globe
                    color: Theme.surfaceContentVariant
                }
                TextInput {
                    id: addr
                    anchors.left: pillIcon.right
                    anchors.leftMargin: 10
                    anchors.right: parent.right
                    anchors.rightMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    font.family: Theme.fontUi
                    font.pixelSize: 14
                    color: Theme.surfaceContent
                    selectionColor: Theme.primaryContainer
                    selectedTextColor: Theme.primaryContainerContent
                    selectByMouse: true
                    clip: true
                    inputMethodHints: Qt.ImhUrlCharactersOnly
                    Accessible.name: qsTr("Address or search")
                    Keys.onReturnPressed: page.go(text)
                    Keys.onEnterPressed: page.go(text)
                    Keys.onEscapePressed: { text = page.currentAddress; page.forceActiveFocus() }
                    onActiveFocusChanged: if (activeFocus) selectAll()
                    Connections {
                        target: page
                        function onCurrentAddressChanged() {
                            if (!addr.activeFocus) addr.text = page.currentAddress
                        }
                    }
                    Txt {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: addr.text.length === 0
                        role: "body"
                        muted: true
                        text: qsTr("Type an address or search")
                    }
                }
            }

            IconButton {
                id: starBtn
                visible: page.browsing && Preferences.webAllowAdd
                anchors.verticalCenter: parent.verticalCenter
                iconPath: Icons.star
                tonal: page.savedIndex() >= 0
                label: page.savedIndex() >= 0 ? qsTr("Remove from Home") : qsTr("Add to Home")
                onClicked: page.toggleSaved()
            }
            IconButton {
                id: shieldBtn
                visible: page.browsing
                anchors.verticalCenter: parent.verticalCenter
                iconPath: Icons.shield
                tonal: Preferences.webAdblock
                label: Preferences.webAdblock
                    ? qsTr("Ad blocker on · %1 stopped").arg(page.blocked)
                    : qsTr("Ad blocker off")
                onClicked: Preferences.webAdblock = !Preferences.webAdblock
            }
            IconButton {
                id: closeBtn
                visible: page.browsing
                anchors.verticalCenter: parent.verticalCenter
                iconPath: Icons.close
                label: qsTr("Close site")
                onClicked: page.close()
            }
        }

        // Loading progress.
        Rectangle {
            id: bar
            anchors.top: toolbar.bottom
            anchors.topMargin: toolbar.visible ? 4 : 0
            width: parent.width
            height: 2
            color: "transparent"
            visible: page.browsing && page.loading && !page.fullScreen
            Rectangle {
                width: parent.width * page.progress / 100
                height: parent.height
                radius: 1
                color: Theme.primary
                Behavior on width { enabled: !Theme.reduceMotion; NumberAnimation { duration: 120 } }
            }
        }

        // ---- The site, or the start page ----
        Rectangle {
            id: frame
            anchors.top: bar.bottom
            anchors.topMargin: 6
            anchors.bottom: parent.bottom
            width: parent.width
            radius: page.fullScreen ? 0 : Theme.radiusLg
            color: Theme.graphite ? "transparent" : Theme.surfaceContainer
            border.width: page.fullScreen ? 0 : 1
            border.color: Theme.outlineVariant
            clip: true

            Loader {
                id: view
                anchors.fill: parent
                anchors.margins: page.fullScreen ? 0 : 3
                active: page.engine && page.browsing
                source: "qrc:/web/WebView.qml"
                onLoaded: {
                    item.adblock = Qt.binding(() => Preferences.webAdblock)
                    item.pageColor = Qt.binding(() => Theme.surface)
                    item.navigated.connect((a) => {
                        page.currentAddress = a
                        page.navigated(a)
                    })
                    if (page.pendingUrl.length > 0)
                        item.load(page.pendingUrl)
                }
                onStatusChanged: if (status === Loader.Error) page.failed = true
            }

            // Start page: what the page is for, and the saved sites.
            Flickable {
                id: start
                anchors.fill: parent
                visible: !page.browsing || page.failed
                contentHeight: startColumn.height + 48
                boundsBehavior: Flickable.StopAtBounds
                clip: true

                Column {
                    id: startColumn
                    x: Math.max(24, (parent.width - width) / 2)
                    y: 36
                    width: Math.min(560, start.width - 48)
                    spacing: 18

                    Icon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 40; height: 40
                        path: Icons.globe
                        color: Theme.primary
                    }
                    Txt {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        role: "headline"
                        size: 22
                        text: page.engine ? qsTr("Which site?") : qsTr("The browser isn't in this build")
                        wrapMode: Text.WordWrap
                    }
                    Txt {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        role: "bodySmall"
                        muted: true
                        wrapMode: Text.WordWrap
                        elide: Text.ElideNone
                        text: !page.engine
                            ? qsTr("This build of NectarLink was made without Qt WebEngine. Build it with the qtwebengine module to open sites here.")
                            : page.failed
                                ? qsTr("The browser couldn't start. Check the log and try again.")
                                : qsTr("Type an address or a search above and press Enter.")
                    }

                    Flow {
                        visible: page.engine && page.sites.length > 0
                        width: parent.width
                        spacing: 10
                        Repeater {
                            model: page.sites
                            delegate: Rectangle {
                                id: tile
                                required property var modelData
                                width: 104; height: 92
                                radius: Theme.radiusLg
                                color: tileTap.pressed ? Theme.surfaceContainerHighest
                                       : (tileHover.hovered ? Theme.surfaceContainerHigh : Theme.surfaceContainer)
                                border.width: 1
                                border.color: Theme.outlineVariant
                                Behavior on color { enabled: !Theme.reduceMotion; ColorAnimation { duration: Theme.fadeFast } }
                                Column {
                                    anchors.centerIn: parent
                                    width: parent.width - 12
                                    spacing: 8
                                    Rectangle {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        width: 36; height: 36; radius: 18
                                        color: Theme.primaryContainer
                                        Txt {
                                            anchors.centerIn: parent
                                            role: "title"
                                            size: 16
                                            color: Theme.primaryContainerContent
                                            text: tile.modelData.name ? tile.modelData.name.charAt(0).toUpperCase() : "?"
                                        }
                                    }
                                    Txt {
                                        width: parent.width
                                        horizontalAlignment: Text.AlignHCenter
                                        role: "bodySmall"
                                        elide: Text.ElideRight
                                        text: tile.modelData.name || ""
                                    }
                                }
                                HoverHandler { id: tileHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { id: tileTap; onTapped: page.go(tile.modelData.url) }
                            }
                        }
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        if (startUrl.length > 0) go(startUrl)
        else if (active) addr.forceActiveFocus()
    }
}
