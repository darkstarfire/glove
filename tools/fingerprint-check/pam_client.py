"""A PAM client in Python: opens a transaction and answers each question with a function.

    rc = authenticate("glove-login", "root", lambda style, text: "answer", rhost=None)
"""
import ctypes
from ctypes import c_char_p, c_int, c_void_p, POINTER, Structure, CFUNCTYPE

pam = ctypes.CDLL("libpam.so.0")
libc = ctypes.CDLL(None)
libc.calloc.restype = c_void_p
libc.strdup.restype = c_void_p
libc.strdup.argtypes = [c_char_p]
SECRET, VISIBLE, ERROR, INFO = 1, 2, 3, 4


class Message(Structure):
    _fields_ = [("style", c_int), ("text", c_char_p)]


class Response(Structure):
    _fields_ = [("text", c_void_p), ("code", c_int)]


CONV = CFUNCTYPE(c_int, c_int, POINTER(POINTER(Message)), POINTER(c_void_p), c_void_p)


class Conv(Structure):
    _fields_ = [("ask", CONV), ("data", c_void_p)]


def authenticate(service, user, answer, rhost=None):
    @CONV
    def ask(n, msgs, out, _):
        r = libc.calloc(n, ctypes.sizeof(Response))
        a = ctypes.cast(r, POINTER(Response))
        for i in range(n):
            m = msgs[i].contents
            said = answer(m.style, m.text.decode())
            if said is not None:
                a[i].text = libc.strdup(said.encode())
        out[0] = r
        return 0

    conv, h = Conv(ask, None), c_void_p()
    assert pam.pam_start(service.encode(), user.encode(), ctypes.byref(conv), ctypes.byref(h)) == 0
    if rhost:
        pam.pam_set_item(h, 4, rhost.encode())
    rc = pam.pam_authenticate(h, 0)
    cred = pam.pam_setcred(h, 2) if rc == 0 else None
    pam.pam_end(h, rc)
    assert cred in (0, None), cred
    return rc
