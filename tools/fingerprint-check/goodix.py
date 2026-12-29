#!/usr/bin/env python3
"""goodix.py DIR: a fprintd that is not there, with a Goodix reader that has no driver until
DIR/driver exists, and is still paired with Windows until DIR/key exists (for screen.sh)."""
import os, sys
import dbus, dbus.service, dbus.mainloop.glib
from gi.repository import GLib

D, NAME = sys.argv[1], "net.reactivated.Fprint"
has = lambda f: os.path.exists(os.path.join(D, f))
fail = lambda kind, text: dbus.DBusException(text, name=f"{NAME}.Error.{kind}")


class Manager(dbus.service.Object):
    @dbus.service.method(f"{NAME}.Manager", out_signature="o")
    def GetDefaultDevice(self):
        if not has("driver"):
            raise fail("NoSuchDevice", "No devices available")
        return "/net/reactivated/Fprint/Device/0"


class Device(dbus.service.Object):
    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, _, prop):
        return {"name": "Goodix 55x4 Fingerprint Sensor (Milan)", "scan-type": "press"}[prop]

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="s", out_signature="a{sv}")
    def GetAll(self, _):
        return {"name": "Goodix 55x4 Fingerprint Sensor (Milan)", "scan-type": "press"}

    @dbus.service.method(f"{NAME}.Device", in_signature="s", out_signature="as")
    def ListEnrolledFingers(self, _):
        raise fail("NoEnrolledPrints", "Failed to discover prints")

    @dbus.service.method(f"{NAME}.Device", in_signature="s")
    def Claim(self, _):
        if not has("key"):
            raise fail("Internal", "Open failed with error: Sensor is not provisioned with the zero PSK (flags 0xbb020003); provision it or supply a key file")

    @dbus.service.method(f"{NAME}.Device")
    def Release(self):
        pass


dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SystemBus()
name = dbus.service.BusName(NAME, bus)
Manager(bus, "/net/reactivated/Fprint/Manager")
Device(bus, "/net/reactivated/Fprint/Device/0")
GLib.MainLoop().run()
