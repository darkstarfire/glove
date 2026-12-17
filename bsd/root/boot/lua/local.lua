-- Glove OS: the loader shows only the glove, in the middle of the black screen (the
-- same place where the splash of the system comes next). Text is black on black.
local core = require("core")
local screen = require("screen")

local function glove()
	if not core.isFramebufferConsole() or not loader.term_putimage then
		return
	end
	local w = tonumber(loader.getenv("screen.width") or "")
	local h = tonumber(loader.getenv("screen.height") or "")
	local font = loader.getenv("screen.font") or "8x16"
	local fw, fh = font:match("(%d+)x(%d+)")
	fw, fh = tonumber(fw), tonumber(fh)
	if not (w and h and fw and fh) then
		return
	end
	-- The image is 256 x 256 pixels; the loader places it by text cells.
	local cols, rows = w // fw, h // fh
	local iw, ih = 256 // fw, 256 // fh
	local x = (cols - iw) // 2 + 1
	local y = (rows - ih) // 2 + 1
	screen.clear()
	loader.term_putimage("/boot/images/glove-logo.png", x, y, x + iw, y + ih, 0)
	screen.setcursor(1, 1)
end

glove()
