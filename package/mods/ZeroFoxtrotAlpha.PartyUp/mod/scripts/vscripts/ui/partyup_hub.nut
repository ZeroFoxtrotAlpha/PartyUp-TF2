untyped
// PartyUp Party page: replaces the old Networks > Inbox. Everything you'd otherwise type in chat:
// party actions, ready up, quick chat, names and groups, member options, and settings.

global function PartyUp_AddHubMenu
global function PartyUp_OpenHub
global function PartyUp_HubNotice

const int HUB_ACTIONS = 12
const int HUB_SETTINGS = 10
const int HUB_INFO = 5
const int HUB_MEMBERS = 8
const float HUB_REFRESH = 0.5

struct
{
	var menu
	var textBox
	var statusLabel
	array<var> actionButtons
	array<var> settingButtons
	array<var> infoLines
	array<var> memberButtons
	array<string> actions  // action id for each visible action button
	array<string> settings // setting id for each setting button
	array<string> memberNames
	string lastNotice = ""
} file

void function PartyUp_AddHubMenu()
{
	AddMenu( "PartyUpHubMenu", $"resource/ui/menus/partyup_hub.menu", PartyUp_InitHubMenu )
}

void function PartyUp_InitHubMenu()
{
	RegisterSignal( "PartyUpHubClosed" )
	file.menu = GetMenu( "PartyUpHubMenu" )
	file.textBox = Hud_GetChild( file.menu, "TextBox" )
	file.statusLabel = Hud_GetChild( file.menu, "BtnStatus" )

	for ( int i = 0; i < HUB_ACTIONS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnAction" + i )
		file.actionButtons.append( button )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_HubActionClicked )
	}
	for ( int i = 0; i < HUB_SETTINGS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnSetting" + i )
		file.settingButtons.append( button )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_HubSettingClicked )
	}
	for ( int i = 0; i < HUB_INFO; i++ )
		file.infoLines.append( Hud_GetChild( file.menu, "BtnInfo" + i ) )
	for ( int i = 0; i < HUB_MEMBERS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnMember" + i )
		file.memberButtons.append( button )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_HubMemberClicked )
	}

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_HubOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_HubClosed )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
}

void function PartyUp_OpenHub()
{
	if ( file.menu == null || GetActiveMenu() == file.menu )
		return
	AdvanceMenu( file.menu )
}

// Called by partyup_ui.nut for every party notice, so the page can show the latest one.
void function PartyUp_HubNotice( string text )
{
	file.lastNotice = text
	if ( file.statusLabel != null )
		Hud_SetText( file.statusLabel, text )
}

void function PartyUp_HubOpened()
{
	Hud_SetText( file.statusLabel, file.lastNotice )
	PartyUp_HubRender()
	thread PartyUp_HubRefresh()
}

void function PartyUp_HubClosed()
{
	Signal( uiGlobal.signalDummy, "PartyUpHubClosed" )
}

void function PartyUp_HubRefresh()
{
	EndSignal( uiGlobal.signalDummy, "PartyUpHubClosed" )
	for ( ;; )
	{
		wait HUB_REFRESH
		PartyUp_HubRender()
	}
}

// ---------------------------------------------------------------- drawing

void function PartyUp_HubRender()
{
	table st = PartyUp_HubStatus()
	bool inParty = false
	bool leader = false
	bool readyCheck = false
	bool meReady = false
	if ( st.steam && st.inParty )
	{
		inParty = true
		if ( st.leader )
			leader = true
		if ( "readyCheck" in st && st.readyCheck )
			readyCheck = true
		if ( "meReady" in st && st.meReady )
			meReady = true
	}
	bool streamer = GetConVarBool( "party_streamer" )

	// ---- party actions
	array<string> labels
	file.actions = []
	if ( !st.steam )
	{
		PartyUp_HubAdd( labels, "none", "Steam isn't connected yet..." )
	}
	else if ( !inParty )
	{
		PartyUp_HubAdd( labels, "create", "Create Party" )
		PartyUp_HubAdd( labels, "invite", "Invite Friends" )
		if ( st.invite != "" )
			PartyUp_HubAdd( labels, "accept", "Join " + ( streamer ? "the" : expect string( st.invite ) + "'s" ) + " Party" )
		PartyUp_HubAdd( labels, "rejoin", "Rejoin Last Party" )
		PartyUp_HubAdd( labels, "groupinvite", "Invite Saved Group (name in box)" )
		PartyUp_HubAdd( labels, "people", "Groups and People..." )
		PartyUp_HubAdd( labels, "more", "More..." )
	}
	else
	{
		PartyUp_HubAdd( labels, "invite", "Invite Friends" )
		if ( readyCheck )
		{
			if ( meReady )
				PartyUp_HubAdd( labels, "unready", "Ready  (click if you're not)" )
			else
				PartyUp_HubAdd( labels, "ready", ">> I'm Ready! <<" )
			if ( leader )
				PartyUp_HubAdd( labels, "readyend", "Cancel Ready Check" )
		}
		else if ( leader )
		{
			PartyUp_HubAdd( labels, "readycheck", "Start Ready Check" )
		}
		PartyUp_HubAdd( labels, "quick", "Quick Chat..." )
		if ( leader )
			PartyUp_HubAdd( labels, "name", "Set Party Name (from box)" )
		PartyUp_HubAdd( labels, "groupsave", "Save Party as Group (name in box)" )
		PartyUp_HubAdd( labels, "groupinvite", "Invite Saved Group (name in box)" )
		PartyUp_HubAdd( labels, "people", "Groups and People..." )
		PartyUp_HubAdd( labels, "more", "More..." )
		PartyUp_HubAdd( labels, "leave", "Leave Party" )
	}
	PartyUp_HubFill( file.actionButtons, labels )

	// ---- settings
	file.settings = [ "follow", "delay", "dnd", "private", "rejoin", "sounds", "compact", "streamer", "colorblind", "password" ]
	int dnd = GetConVarInt( "party_dnd" )
	array<string> settingLabels = [
		"Follow Leader: " + PartyUp_OnOff( GetConVarBool( "party_follow" ) ),
		"Follow Warning: " + GetConVarInt( "party_follow_delay" ) + "s",
		"Do Not Disturb: " + ( dnd == 1 ? "ON" : ( dnd == 2 ? "FAVORITES ONLY" : "OFF" ) ),
		"Private Party: " + PartyUp_OnOff( GetConVarBool( "party_private" ) ),
		"Auto-Rejoin: " + PartyUp_OnOff( GetConVarBool( "party_autorejoin" ) ),
		"Sounds: " + PartyUp_OnOff( GetConVarBool( "party_sounds" ) ),
		"Compact Chat: " + PartyUp_OnOff( GetConVarBool( "party_compact" ) ),
		"Streamer Mode: " + PartyUp_OnOff( streamer ),
		"Colorblind Colors: " + PartyUp_OnOff( GetConVarBool( "party_colorblind" ) ),
		GetConVarString( "party_share_password" ) == "" ? "Share Server Password (from box)" : "Stop Sharing Server Password"
	]
	PartyUp_HubFill( file.settingButtons, settingLabels )

	// ---- info
	array<string> info
	if ( !st.steam )
	{
		info.append( "Steam: " + ( "error" in st ? expect string( st.error ) : "not connected" ) )
	}
	else if ( !inParty )
	{
		info.append( "You're not in a party." )
		string invite = expect string( st.invite )
		info.append( invite != "" ? ( streamer ? "You have a party invite." : invite + " invited you to a party." ) : "Create one and invite Steam friends." )
	}
	else
	{
		string partyName = "partyName" in st ? expect string( st.partyName ) : ""
		info.append( ( partyName != "" ? partyName + "   " : "" ) + "Leader: " + ( streamer && !leader ? "(hidden)" : expect string( st.leaderName ) ) )
		string server = expect string( st.server )
		string exact = ( "serverId" in st && st.serverId != "" ) ? " (exact)" : ""
		info.append( "Leader is on: " + ( server == "" ? "menus / lobby" : server + exact ) )
		if ( readyCheck )
		{
			int readyCount = 0
			foreach ( r in expect array( st.readyList ) )
			{
				if ( r )
					readyCount++
			}
			int total = expect array( st.members ).len()
			info.append( "READY CHECK: " + readyCount + "/" + total + " ready" + ( meReady ? "" : "   (you're not ready yet)" ) )
		}
		else if ( !leader )
		{
			info.append( "The leader can start a ready check." )
		}
	}
	string update = PartyUp_UpdateNotice()
	if ( update != "" )
		info.append( update )
	PartyUp_HubFill( file.infoLines, info )

	// ---- members (click for options)
	file.memberNames = []
	array<string> memberLabels
	if ( inParty )
	{
		string me = expect string( st.me )
		string leaderName = expect string( st.leaderName )
		int n = 0
		array readyList = "readyList" in st ? expect array( st.readyList ) : []
		foreach ( m in expect array( st.members ) )
		{
			string name = expect string( m )
			bool isReady = n < readyList.len() && readyList[ n ] == true
			n++
			file.memberNames.append( name )
			string shown = ( streamer && name != me ) ? "Party member " + n : name
			if ( name == leaderName )
				shown += "  [Lead]"
			if ( name == me )
				shown += "  (you)"
			if ( readyCheck )
				shown = ( isReady ? "[READY]  " : "[waiting]  " ) + shown
			memberLabels.append( shown )
		}
	}
	PartyUp_HubFill( file.memberButtons, memberLabels )
	Hud_SetText( Hud_GetChild( file.menu, "HeaderC" ), inParty ? "MEMBERS (" + file.memberNames.len() + "/8)" : "MEMBERS" )
}

void function PartyUp_HubAdd( array<string> labels, string id, string label )
{
	file.actions.append( id )
	labels.append( label )
}

void function PartyUp_HubFill( array<var> buttons, array<string> labels )
{
	foreach ( i, button in buttons )
	{
		if ( i < labels.len() )
		{
			Hud_SetText( button, labels[ i ] )
			Hud_Show( button )
		}
		else
		{
			Hud_SetText( button, "" )
			Hud_Hide( button )
		}
	}
}

string function PartyUp_OnOff( bool on )
{
	return on ? "ON" : "OFF"
}

// ---------------------------------------------------------------- clicks

string function PartyUp_HubText()
{
	return strip( Hud_GetUTF8Text( file.textBox ) )
}

void function PartyUp_HubRun( string command )
{
	PartyUp_ChatCommand( command )
	PartyUp_HubRender()
}

void function PartyUp_HubActionClicked( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	if ( index >= file.actions.len() )
		return
	string action = file.actions[ index ]
	string text = PartyUp_HubText()

	switch ( action )
	{
		case "create":
			PU_HubCreate()
			break
		case "invite":
			PartyUp_OpenInviteMenu()
			break
		case "accept":
			PU_HubAccept()
			break
		case "rejoin":
			PartyUp_HubRun( "rejoin" )
			break
		case "readycheck":
			PartyUp_HubRun( "readycheck" )
			break
		case "ready":
			PartyUp_HubRun( "ready" )
			break
		case "unready":
			PartyUp_HubRun( "unready" )
			break
		case "readyend":
			PartyUp_HubRun( "readycheck cancel" )
			break
		case "people":
			PartyUp_HubPeopleDialog()
			break
		case "more":
			PartyUp_HubMoreDialog()
			break
		case "quick":
			PartyUp_HubQuickDialog()
			break
		case "name":
			PartyUp_HubRun( "name " + text )
			break
		case "groupsave":
		case "groupinvite":
			if ( text == "" )
				PartyUp_HubNotice( "Type a group name in the box first." )
			else
				PartyUp_HubRun( "group " + ( action == "groupsave" ? "save " : "invite " ) + text )
			break
		case "leave":
			PU_HubLeave()
			break
	}
}

void function PartyUp_HubSettingClicked( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	if ( index >= file.settings.len() )
		return

	switch ( file.settings[ index ] )
	{
		case "follow":
			if ( GetConVarBool( "party_follow" ) )
			{
				SetConVarBool( "party_follow", false )
				PartyUp_HubNotice( "Stopped following the party leader." )
			}
			else
			{
				SetConVarBool( "party_follow", true )
				SetConVarInt( "party_follow_reset", GetConVarInt( "party_follow_reset" ) + 1 )
				PartyUp_HubNotice( "Following the party leader." )
			}
			break
		case "delay":
		{
			int delay = GetConVarInt( "party_follow_delay" )
			int next = delay < 4 ? 4 : ( delay < 8 ? 8 : ( delay < 15 ? 15 : ( delay < 30 ? 30 : 0 ) ) )
			SetConVarInt( "party_follow_delay", next )
			break
		}
		case "dnd":
			SetConVarInt( "party_dnd", ( GetConVarInt( "party_dnd" ) + 1 ) % 3 )
			break
		case "private":
			SetConVarBool( "party_private", !GetConVarBool( "party_private" ) )
			break
		case "rejoin":
			SetConVarBool( "party_autorejoin", !GetConVarBool( "party_autorejoin" ) )
			break
		case "sounds":
			SetConVarBool( "party_sounds", !GetConVarBool( "party_sounds" ) )
			break
		case "compact":
			SetConVarBool( "party_compact", !GetConVarBool( "party_compact" ) )
			break
		case "streamer":
			SetConVarBool( "party_streamer", !GetConVarBool( "party_streamer" ) )
			break
		case "colorblind":
			SetConVarBool( "party_colorblind", !GetConVarBool( "party_colorblind" ) )
			break
		case "password":
			if ( GetConVarString( "party_share_password" ) != "" )
			{
				SetConVarString( "party_share_password", "" )
				PartyUp_HubNotice( "Stopped sharing the server password." )
			}
			else if ( PartyUp_HubText() == "" )
			{
				PartyUp_HubNotice( "Type the server password in the box first. Only your party gets it." )
			}
			else
			{
				SetConVarString( "party_share_password", PartyUp_HubText() )
				Hud_SetText( file.textBox, "" )
				PartyUp_HubNotice( "Your server password will be shared with the party." )
			}
			break
	}
	PartyUp_HubRender()
}

// ---------------------------------------------------------------- dialogs

void function PartyUp_HubMemberClicked( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	if ( index >= file.memberNames.len() )
		return
	table st = PartyUp_HubStatus()
	if ( !st.steam || !st.inParty )
		return

	string name = file.memberNames[ index ]
	if ( name == expect string( st.me ) )
	{
		PartyUp_HubNotice( "That's you." )
		return
	}
	bool streamer = GetConVarBool( "party_streamer" )

	DialogData dialogData
	dialogData.header = streamer ? "PARTY MEMBER" : name
	dialogData.message = "What do you want to do?"
	if ( st.leader )
	{
		AddDialogButton( dialogData, "Make Party Leader", void function() : ( name ) { PartyUp_HubRun( "lead " + name ) } )
		AddDialogButton( dialogData, "Remove from Party", void function() : ( name ) { PartyUp_HubRun( "kick " + name ) } )
	}
	AddDialogButton( dialogData, "Mute in Party Chat", void function() : ( name ) { PartyUp_HubRun( "mute " + name ) } )
	AddDialogButton( dialogData, "Unmute", void function() : ( name ) { PartyUp_HubRun( "unmute " + name ) } )
	AddDialogButton( dialogData, "Add to Favorites", void function() : ( name ) { PartyUp_HubRun( "fav " + name ) } )
	AddDialogButton( dialogData, "Block", void function() : ( name ) { PartyUp_HubRun( "block " + name ) } )
	AddDialogButton( dialogData, "#CANCEL" )
	OpenDialog( dialogData )
}

void function PartyUp_HubQuickDialog()
{
	DialogData dialogData
	dialogData.header = "QUICK CHAT"
	dialogData.message = "Send to your party:"
	// Same numbers as /p q: 1 Ready!, 2 Need help!, 4 On my way., 5 Regroup!, 8 GG!
	array<string> labels = [ "Ready!", "Need help!", "On my way.", "Regroup!", "GG!" ]
	array<int> numbers = [ 1, 2, 4, 5, 8 ]
	for ( int i = 0; i < labels.len(); i++ )
	{
		int number = numbers[ i ]
		AddDialogButton( dialogData, labels[ i ], void function() : ( number ) { PartyUp_HubRun( "q " + number ) } )
	}
	AddDialogButton( dialogData, "#CANCEL" )
	OpenDialog( dialogData )
}

// Saved groups, favorites, muted and blocked people, with ways to remove them.
void function PartyUp_HubPeopleDialog()
{
	table st = PartyUp_HubStatus()
	if ( !st.steam )
		return
	bool streamer = GetConVarBool( "party_streamer" )
	string message = "Saved groups: " + PartyUp_HubListText( st, "groups", false ) + "\n"
	message += "Favorites: " + PartyUp_HubListText( st, "favoriteNames", streamer ) + "\n"
	message += "Muted: " + PartyUp_HubListText( st, "mutedNames", streamer ) + "\n"
	message += "Blocked: " + PartyUp_HubListText( st, "blockedNames", streamer ) + "\n\n"
	message += "Type a group or player name in the box at the top, then pick below. Block works on anyone in your party or Steam friends list."

	DialogData dialogData
	dialogData.header = "GROUPS AND PEOPLE"
	dialogData.message = message
	AddDialogButton( dialogData, "Delete Saved Group", void function() { PartyUp_HubWithText( "group delete " ) } )
	AddDialogButton( dialogData, "Remove from Favorites", void function() { PartyUp_HubWithText( "unfav " ) } )
	AddDialogButton( dialogData, "Unmute", void function() { PartyUp_HubWithText( "unmute " ) } )
	AddDialogButton( dialogData, "Block", void function() { PartyUp_HubWithText( "block " ) } )
	AddDialogButton( dialogData, "Unblock", void function() { PartyUp_HubWithText( "unblock " ) } )
	AddDialogButton( dialogData, "#CANCEL" )
	OpenDialog( dialogData )
}

string function PartyUp_HubListText( table st, string key, bool hideNames )
{
	if ( !( key in st ) )
		return "none"
	array list = expect array( st[ key ] )
	if ( list.len() == 0 )
		return "none"
	if ( hideNames )
		return list.len() + " (names hidden in streamer mode)"
	array<string> names
	foreach ( item in list )
		names.append( expect string( item ) )
	return PU_HubJoin( names, ", " )
}

// Runs a command that needs the name typed in the box.
void function PartyUp_HubWithText( string command )
{
	string text = PartyUp_HubText()
	if ( text == "" )
	{
		PartyUp_HubNotice( "Type the name in the box at the top first." )
		return
	}
	PartyUp_HubRun( command + text )
}

// Things that used to be chat-only: webhook, diagnostics, updates, key binds, the command list.
void function PartyUp_HubMoreDialog()
{
	bool webhookOn = GetConVarString( "party_webhook" ) != ""
	DialogData dialogData
	dialogData.header = "MORE"
	dialogData.message = "Discord webhook: " + ( webhookOn ? "ON" : "OFF" ) + ". To set one, paste the webhook link in the box at the top first; when you lead, joining a server posts it to that channel."
	AddDialogButton( dialogData, "Diagnostics", void function() { PartyUp_HubLinesDialog( "DIAGNOSTICS", PartyUp_DiagLines() ) } )
	AddDialogButton( dialogData, "Check for Updates", void function() { PartyUp_HubRun( "update" ) } )
	if ( webhookOn )
		AddDialogButton( dialogData, "Turn Off Discord Webhook", void function() { PartyUp_HubRun( "webhook off" ) } )
	else
		AddDialogButton( dialogData, "Set Discord Webhook (link in box)", void function() { PartyUp_HubWithText( "webhook " ) } )
	AddDialogButton( dialogData, "Key Bind Tips", void function() { PartyUp_HubLinesDialog( "KEY BINDS", PartyUp_KeyLines() ) } )
	AddDialogButton( dialogData, "All Chat Commands", void function() { PartyUp_HubLinesDialog( "CHAT COMMANDS", PartyUp_HelpLines() ) } )
	AddDialogButton( dialogData, "#CANCEL" )
	OpenDialog( dialogData )
}

void function PartyUp_HubLinesDialog( string header, array<string> lines )
{
	DialogData dialogData
	dialogData.header = header
	dialogData.message = PU_HubJoin( lines, "\n" )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

string function PU_HubJoin( array<string> parts, string sep )
{
	string out = ""
	foreach ( i, part in parts )
		out += ( i == 0 ? "" : sep ) + part
	return out
}

// ---------------------------------------------------------------- plugin bridge

table function PartyUp_HubStatus()
{
	table st = DecodeJSON( PU_HubStatusText() )
	if ( !( "steam" in st ) )
		st.steam <- false
	return st
}

string function PU_HubStatusText()
{
	#if PARTYUP
		return PartyUp_Status()
	#else
		return "{\"steam\":false,\"error\":\"PartyUp plugin not loaded\"}"
	#endif
}

void function PU_HubCreate()
{
	#if PARTYUP
		PartyUp_Create()
	#else
	#endif
}

void function PU_HubAccept()
{
	#if PARTYUP
		PartyUp_AcceptInvite()
	#else
	#endif
}

void function PU_HubLeave()
{
	#if PARTYUP
		PartyUp_Leave()
	#else
	#endif
}
