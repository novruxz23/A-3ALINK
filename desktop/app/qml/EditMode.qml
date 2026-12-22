// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import app.nectarlink

// Edit mode: while it is on, a click on any text renames it and the menu
// entries can be hidden (and brought back). The edits are saved in the app's
// data folder and survive restarts; every change, and every setting changed
// while the mode is on, is also written to NectarLink-degisiklik-kaydi.txt
// on the desktop, so that file can be sent to describe what was changed.
QtObject {
    id: mode

    property bool active: false
    // Renamed texts: "t:<original text>" -> new text.
    property var texts: ({})
    // Hidden menu entries: "n:<id>" -> true.
    property var hiddenNav: ({})
    // The text being renamed in the edit sheet ("" when none).
    property string editing: ""
    property bool loaded: false

    function setActive(on) {
        if (on === active)
            return
        active = on
        EditStore.setActive(on)
    }

    function textFor(original) {
        const v = texts["t:" + original]
        return v === undefined ? original : v
    }
    function isRenamed(original) {
        return original.length > 0 && texts["t:" + original] !== undefined
    }
    function isNavHidden(id) {
        return id.length > 0 && hiddenNav["n:" + id] === true
    }

    function beginEdit(original) {
        if (!active || original.length === 0 || original.length > 200)
            return
        editing = original
    }
    function cancelEdit() { editing = "" }

    // Renames every occurrence of `original` to `value`.
    function rename(original, value) {
        const next = Object.assign({}, texts)
        const clean = value.trim()
        if (clean.length === 0 || clean === original) {
            if (next["t:" + original] === undefined) {
                editing = ""
                return
            }
            delete next["t:" + original]
            EditStore.log("METIN SIFIRLANDI  \"" + original + "\"")
        } else {
            next["t:" + original] = clean
            EditStore.log("METIN  \"" + original + "\" -> \"" + clean + "\"")
        }
        texts = next
        editing = ""
        persist()
    }

    function hideNav(id, label) {
        if (!active || id.length === 0 || isNavHidden(id))
            return
        const next = Object.assign({}, hiddenNav)
        next["n:" + id] = true
        hiddenNav = next
        EditStore.log("MENU GIZLENDI  " + id + " (" + label + ")")
        persist()
    }
    function showNav(id, label) {
        if (!isNavHidden(id))
            return
        const next = Object.assign({}, hiddenNav)
        delete next["n:" + id]
        hiddenNav = next
        EditStore.log("MENU GERI GETIRILDI  " + id + " (" + label + ")")
        persist()
    }

    function resetAll() {
        texts = ({})
        hiddenNav = ({})
        editing = ""
        EditStore.log("TUMU SIFIRLANDI (metinler ve menu varsayilana donduruldu)")
        persist()
    }

    function persist() {
        EditStore.save(JSON.stringify({ texts: texts, hiddenNav: hiddenNav }))
    }

    function load() {
        try {
            const data = JSON.parse(EditStore.load())
            texts = data.texts || ({})
            // First run: the Guide entry starts hidden (edit mode brings it back).
            hiddenNav = data.hiddenNav || ({ "n:guide": true })
        } catch (e) {
            console.warn("edit mode: can't read saved edits:", e)
        }
        loaded = true
    }

    Component.onCompleted: load()
}
