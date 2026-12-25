untyped
// Party Settings. The switches change their setting by themselves, the way the
// game's own options do; this only labels them and explains the one you're on.

global function PartyUp_AddSettingsMenu

struct
{
	var menu
	var description
	var nameBox
	var nameButton
	string savedName = ""
	table<var, string> help
} file

void function PartyUp_AddSettingsMenu()
{
	AddMenu( "PartyUpSettingsMenu", $"resource/ui/menus/partyup_settings.menu", PartyUp_InitSettingsMenu )
}

void function PartyUp_InitSettingsMenu()
{
	file.menu = GetMenu( "PartyUpSettingsMenu" )
	file.description = Hud_GetChild( file.menu, "Description" )
	file.nameBox = Hud_GetChild( file.menu, "TxtName" )
	file.nameButton = Hud_GetChild( file.menu, "BtnName" )

	PartyUp_Setting( "SwchFollow", "Follow Leader", "When the party leader joins a match, you join it too." )
	PartyUp_Setting( "SwchDelay", "Follow Countdown", "How long you get to finish up when the leader moves on while you're still in a match." )
	PartyUp_Setting( "SwchWait", "Wait When Full", "If the leader's server is full, wait in the lobby and join as soon as a slot opens. The party gets in one after the other." )
	PartyUp_Setting( "SwchAfk", "AFK Detection", "Five minutes without a key, mouse or controller marks you AFK. The party doesn't have to wait for you, and you join them when you're back." )
	PartyUp_Setting( "SwchHud", "Party HUD", "Lists your party during a match: who's alive, whose Titan is ready, and who's talking." )
	PartyUp_Setting( "SwchMarkers", "Party Markers", "Shows teammates from your party through walls, and the pings the party sends. Pings have their own key in Key Bindings." )
	PartyUp_Setting( "SwchCompact", "Compact Chat", "Keeps notices like \"Thunder is Ready\" out of the chat. The Party page still shows them." )
	PartyUp_Setting( "SwchColorblind", "Colorblind Colors", "Yellow and white for party chat instead of purple and blue." )
	PartyUp_Setting( "BtnKeys", "Key Bindings", "Push to talk, mute, quick chat, ping, ready up and the Party page. They're under PartyUp at the bottom of the list." )
	PartyUp_Setting( "SwchSounds", "Party Sounds", "Sounds for invites, party chat and pings." )
	PartyUp_Setting( "BtnVoice", "Voice Chat", "Talk to your party anywhere, in menus and in matches. Pick your microphone and output, set how loud everyone is, and when the party hears you." )
	PartyUp_Setting( "SwchPrivate", "Private Party", "While you lead, only people you invite can join. Otherwise your Steam friends can join you from Steam." )
	PartyUp_Setting( "SwchDnd", "Do Not Disturb", "Ignores party invites, or lets only your favorites invite you." )
	PartyUp_Setting( "SwchStreamer", "Streamer Mode", "Hides everyone else's names on the party screens and in party chat." )
	PartyUp_Setting( "SwchSong", "Share Spotify Song", "Shows the party what you're listening to in Spotify on this PC." )
	PartyUp_Setting( "SwchDiscord", "Discord Status", "Shows your match and your party on Discord, where friends can ask to join.\n\nPartyUp Only turns off Northstar's own Discord status, so there's just one. That changes the next time you start the game." )
	// A narrow button: the other kind of button text shrinks with the button.
	Hud_SetText( file.nameButton, "Set Name" )
	string nameHelp = "Gives the party a name everyone sees. Leave it empty for no name. It's saved when you leave this page, too."
	file.help[ file.nameButton ] <- nameHelp
	file.help[ file.nameBox ] <- nameHelp
	AddButtonEventHandler( file.nameButton, UIE_GET_FOCUS, PartyUp_SettingFocused )
	AddButtonEventHandler( file.nameBox, UIE_GET_FOCUS, PartyUp_SettingFocused )
	AddButtonEventHandler( file.nameBox, UIE_CHANGE, PartyUp_SettingsNameTyped )

	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnVoice" ), UIE_CLICK, PartyUp_SettingsVoice )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnKeys" ), UIE_CLICK, PartyUp_SettingsKeys )
	AddButtonEventHandler( file.nameButton, UIE_CLICK, PartyUp_SettingsName )

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_SettingsOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_SettingsClosed )
	AddMenuFooterOption( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
}

void function PartyUp_Setting( string name, string label, string help )
{
	PartyUp_SettingButton( Hud_GetChild( file.menu, name ), label, help )
}

void function PartyUp_SettingButton( var button, string label, string help )
{
	SetButtonRuiText( button, label )
	file.help[ button ] <- help
	AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_SettingFocused )
}

void function PartyUp_SettingFocused( var button )
{
	Hud_SetText( file.description, file.help[ button ] )
}

void function PartyUp_SettingsOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	SetButtonRuiText( Hud_GetChild( file.menu, "BtnVoice" ), "Voice Chat: " + PartyUp_VoiceMode() )
	table st = PartyUp_GetStatus()
	bool leader = st.inParty == true && st.leader == true
	array<string> nameParts = [ "ImgNameHeader", "LblNameHeader", "TxtName", "BtnName" ]
	foreach ( part in nameParts )
		Hud_SetVisible( Hud_GetChild( file.menu, part ), leader )
	Hud_SetEnabled( file.nameBox, leader )
	Hud_SetEnabled( file.nameButton, leader )
	file.savedName = expect string( st.partyName )
	Hud_SetText( file.nameBox, file.savedName )
	Hud_SetText( file.nameButton, "Set Name" )

	// Nothing to turn on until Discord knows about PartyUp.
	bool discord = GetConVarString( "party_discord_app" ) != ""
	Hud_SetVisible( Hud_GetChild( file.menu, "SwchDiscord" ), discord )
	Hud_SetEnabled( Hud_GetChild( file.menu, "SwchDiscord" ), discord )
}

void function PartyUp_SettingsClosed()
{
	PartyUp_SettingsName( null )
	SavePlayerSettings()
}

void function PartyUp_SettingsVoice( var button )
{
	PartyUp_SettingsName( null )
	AdvanceMenu( GetMenu( "PartyUpVoiceMenu" ) )
}

void function PartyUp_SettingsKeys( var button )
{
	PartyUp_SettingsName( null ) // coming back fills the box in again
	AdvanceMenu( GetMenu( "MouseKeyboardBindingsMenu" ) )
}

void function PartyUp_SettingsName( var button )
{
	table st = PartyUp_GetStatus()
	string name = strip( Hud_GetUTF8Text( file.nameBox ) )
	if ( st.inParty != true || st.leader != true || name == file.savedName )
		return
	file.savedName = name
	PartyUp_ChatCommand( "name " + name )
	Hud_SetText( file.nameButton, "Saved" )
}

void function PartyUp_SettingsNameTyped( var box )
{
	if ( strip( Hud_GetUTF8Text( file.nameBox ) ) != file.savedName )
		Hud_SetText( file.nameButton, "Set Name" )
}
