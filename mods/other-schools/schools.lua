-- The folders in moves are called as the choices of the setting are. This is
-- told as a game begins or is loaded, and as another is chosen: he goes over to
-- it in the middle of a stride, and a swing he has begun he ends first. With the
-- rule off he moves as himself again.
function settings_changed(e)
    move_as(0, this.settings.school)
end
