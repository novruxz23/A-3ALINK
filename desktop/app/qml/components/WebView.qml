// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtWebEngine

// The Web page's browser view, the only web view in the app. A plain file in
// the resources (:/web/WebView.qml), not part of the compiled QML module,
// because it imports Qt WebEngine: the Web page loads it only when
// WebInfo.available() says this build has the engine. It imports nothing
// of the app's, so the page hands it everything it needs.
Item {
    id: root

    // The Web page sets these.
    property bool adblock: true
    property color pageColor: "#ffffff"

    // What the Web page shows.
    readonly property bool canGoBack: web.canGoBack
    readonly property bool canGoForward: web.canGoForward
    readonly property bool loading: web.loading
    readonly property int progress: web.loadProgress
    readonly property string address: web.url.toString()
    readonly property string pageTitle: web.title
    readonly property bool fullScreen: web.isFullScreen

    signal navigated(string address)

    function load(target) { web.url = target }
    function back() { web.goBack() }
    function forward() { web.goForward() }
    function reload() { web.reload() }
    function stop() { web.stop() }

    clip: true

    WebEngineScript {
        id: adScript
        name: "nectarlink-adblock"
        sourceUrl: "qrc:/web/adblock.js"
        injectionPoint: WebEngineScript.DocumentCreation
        worldId: WebEngineScript.MainWorld
        runOnSubframes: true
    }

    WebEngineView {
        id: web
        anchors.fill: parent
        backgroundColor: root.pageColor
        userScripts.collection: root.adblock ? [adScript] : []

        settings.fullScreenSupportEnabled: true
        settings.javascriptCanOpenWindows: true
        settings.javascriptCanAccessClipboard: true
        settings.focusOnNavigationEnabled: true
        settings.errorPageEnabled: true

        onUrlChanged: root.navigated(web.url.toString())

        // A pop-up the person didn't click for is dropped. One they did click
        // for opens in this view, since the page has no tabs.
        onNewWindowRequested: (request) => {
            if (request.userInitiated)
                web.url = request.requestedUrl
        }

        // Links that try to open another app (intent:, market:, a store's own
        // scheme) go nowhere; only pages open.
        onNavigationRequested: (request) => {
            const scheme = request.url.toString().split(":")[0].toLowerCase()
            const allowed = ["http", "https", "about", "data", "blob", "file", "qrc", "view-source"]
            if (allowed.indexOf(scheme) < 0)
                request.action = WebEngineNavigationRequest.IgnoreRequest
        }

        onFullScreenRequested: (request) => request.accept()
    }
}
