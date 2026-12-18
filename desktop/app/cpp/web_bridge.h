// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include <cstdint>

// The Web page's browser engine (Qt WebEngine) and its ad blocker. Only the
// Web page uses it: nothing else in the app is a web view.
//
// Built from `web_bridge.cpp`, which build.rs compiles with the WebEngine
// when the Qt it builds against has the module, and as empty stubs when not
// (then `web_engine_available` is false and the Web page says so).

// Before QGuiApplication is created (Qt requires it): lets Qt Quick share
// GL contexts with the engine and registers its QML types.
void web_engine_init();

// After QGuiApplication exists, before the Web page loads: puts the ad
// blocker on the engine's default profile and accepts downloads.
void web_attach_profile();

// Turns the ad blocker on or off. Any thread, any time.
void web_set_adblock(bool on);

// Requests the ad blocker has stopped since the app started.
int32_t web_blocked_count();

// True when this build has the engine.
bool web_engine_available();
