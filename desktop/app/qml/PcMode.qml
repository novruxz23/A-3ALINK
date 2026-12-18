// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import app.nectarlink

// Which PC this is: "1" (the 1st PC controls the 2nd), "2" (the 2nd PC is
// controlled and can't control the 1st), or "" until it is chosen. Phones
// control both. The choice is kept by the app (PcRole) and announced to
// linked devices.
QtObject {
    id: mode

    property string role: PcRole.get()
    readonly property bool chosen: role.length > 0

    function choose(value) {
        PcRole.set(value)
        role = value
    }
    // Asks again, at the choice screen.
    function reset() {
        PcRole.set("")
        role = ""
    }
}
