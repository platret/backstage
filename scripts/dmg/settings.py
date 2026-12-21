import os

app = defines["app"]
art = defines["art"]

files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.path.join(app, "Contents/Resources/AppIcon.icns")
background = os.path.join(art, "backdrop.png")

filesystem = "HFS+"
format = "ULFO"

window_rect = ((240, 160), (720, 460 + 32))
default_view = "icon-view"
show_toolbar = False
show_sidebar = False
show_status_bar = False
show_tab_view = False
show_pathbar = False

arrange_by = None
icon_size = 128
text_size = 13
label_pos = "bottom"
icon_locations = {
    "Backstage.app": (220, 236),
    "Applications": (500, 236),
}
