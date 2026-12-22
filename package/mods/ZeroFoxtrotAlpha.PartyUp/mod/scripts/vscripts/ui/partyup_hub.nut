untyped
// PartyUp Party page: replaces the old Networks > Inbox. Everything you'd otherwise type in chat:
// party actions, ready up, quick chat, party name, people, member options, and settings.

global function PartyUp_AddHubMenu
global function PartyUp_OpenHub
global function PartyUp_HubNotice

const int HUB_ACTIONS = 12
const int HUB_SETTINGS = 10
const int HUB_INFO = 5
const int HUB_MEMBERS = 8
const int PEOPLE_PER_PAGE = 9 // with Back, Invite All Recent and More people: 12 rows
const float HUB_REFRESH = 0.5

struct
{
	var menu
	var textBox
	var boxLabel
	var setNameButton
	var statusLabel
	array<var> actionButtons
	array<var> settingButtons
	array<var> infoLines
	array<var> memberButtons
	array<var> readyTags // green Ready / red Not Ready, drawn over the right end of each member
	array<string> actions  // action id for each visible action button
	array<string> settings // setting id for each setting button
	array<string> memberNames
	string lastNotice = ""
	// The Party column can switch to a sub-list (dialogs only hold 4 buttons):
	// "main", "quick", "member", "people", "person" or "more". modeName is the member for
	// "member"; modeId/modeName the person (Steam ID) for "person".
	string mode = "main"
	string modeName = ""
	string modeId = ""
	int peoplePage = 0
	// Waiting for the network check to finish, to show its result.
	bool netPending = false
	var netRunsBefore = 0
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
	file.boxLabel = Hud_GetChild( file.menu, "BtnBoxLabel" )
	file.setNameButton = Hud_GetChild( file.menu, "BtnSetName" )
	AddButtonEventHandler( file.setNameButton, UIE_CLICK, PartyUp_HubSetNameClicked )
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
		file.readyTags.append( Hud_GetChild( file.menu, "ReadyTag" + i ) )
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
	file.mode = "main"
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
	bool meReady = false
	int notReady = 0
	if ( st.steam && st.inParty )
	{
		inParty = true
		if ( st.leader )
			leader = true
		if ( "meReady" in st && st.meReady )
			meReady = true
		if ( "notReady" in st )
			notReady = expect array( st.notReady ).len()
	}
	bool streamer = GetConVarBool( "party_streamer" )

	// The network check finished: show what it found.
	if ( file.netPending && "netRuns" in st && st.netRuns != file.netRunsBefore )
	{
		file.netPending = false
		array<string> netLines
		foreach ( line in expect array( st.netLines ) )
			netLines.append( expect string( line ) )
		PartyUp_HubLinesDialog( "CAN I HOST?", netLines )
	}

	// ---- party actions
	array<string> labels
	file.actions = []
	if ( file.mode == "member" && ( !inParty || !file.memberNames.contains( file.modeName ) ) )
		file.mode = "main"
	if ( !st.steam && file.mode != "more" )
		file.mode = "main"
	Hud_SetText( Hud_GetChild( file.menu, "HeaderA" ), PartyUp_HubModeTitle( streamer ) )
	// The text box is only for naming the party (leader). Everything else is a click.
	if ( leader && file.mode == "main" )
	{
		Hud_Show( file.textBox )
		Hud_Show( file.boxLabel )
		Hud_Show( file.setNameButton )
	}
	else
	{
		Hud_Hide( file.textBox )
		Hud_Hide( file.boxLabel )
		Hud_Hide( file.setNameButton )
	}
	if ( file.mode != "main" )
	{
		PartyUp_HubSubmenu( labels, leader, streamer )
	}
	else if ( !st.steam )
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
		PartyUp_HubAdd( labels, "people", "People and Recent..." )
		PartyUp_HubAdd( labels, "more", "More..." )
	}
	else
	{
		if ( PartyUp_CanRejoinLeader( st ) )
			PartyUp_HubAdd( labels, "rejoinmatch", ">> Rejoin " + ( streamer ? "the Leader's" : expect string( st.leaderName ) + "'s" ) + " Match <<" )
		string leaderRejoin = PartyUp_LeaderRejoinLabel( st )
		if ( leaderRejoin != "" )
			PartyUp_HubAdd( labels, "rejoinmatch", leaderRejoin )
		PartyUp_HubAdd( labels, "invite", "Invite Friends" )
		// Members ready up; the leader can only open the server browser or start a private
		// match once everyone is ready.
		if ( !leader )
		{
			if ( meReady )
				PartyUp_HubAdd( labels, "unready", "Ready  (Click to Undo)" )
			else
				PartyUp_HubAdd( labels, "ready", ">> I'm Ready <<" )
		}
		if ( leader )
		{
			string hostMode = "hostMode" in st ? expect string( st.hostMode ) : ""
			if ( hostMode == "" )
			{
				PartyUp_HubAdd( labels, "host", notReady > 0 ? "Host Private Match  (" + notReady + " Not Ready)" : "Host Private Match" )
			}
			else
				PartyUp_HubAdd( labels, "hoststop", "Stop Hosting" )
		}
		// Quick Chat is for matches: shown on the in-game Party menu, not in the lobby.
		if ( IsConnected() && !IsLobby() )
			PartyUp_HubAdd( labels, "quick", "Quick Chat..." )
		PartyUp_HubAdd( labels, "people", "People and Recent..." )
		PartyUp_HubAdd( labels, "more", "More..." )
		PartyUp_HubAdd( labels, "leave", "Leave Party" )
	}
	PartyUp_HubFill( file.actionButtons, labels )

	// ---- settings
	file.settings = [ "follow", "delay", "dnd", "private", "sounds", "compact", "streamer", "colorblind" ]
	int dnd = GetConVarInt( "party_dnd" )
	array<string> settingLabels = [
		"Follow Leader: " + PartyUp_OnOff( GetConVarBool( "party_follow" ) ),
		"Follow Warning: " + GetConVarInt( "party_follow_delay" ) + "s",
		"Do Not Disturb: " + ( dnd == 1 ? "ON" : ( dnd == 2 ? "FAVORITES ONLY" : "OFF" ) ),
		"Private Party: " + PartyUp_OnOff( GetConVarBool( "party_private" ) ),
		"Sounds: " + PartyUp_OnOff( GetConVarBool( "party_sounds" ) ),
		"Compact Chat: " + PartyUp_OnOff( GetConVarBool( "party_compact" ) ),
		"Streamer Mode: " + PartyUp_OnOff( streamer ),
		"Colorblind Colors: " + PartyUp_OnOff( GetConVarBool( "party_colorblind" ) )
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
		string hostLine = PartyUp_HubHostLine( st, leader )
		if ( hostLine != "" )
			info.append( hostLine )
		int others = expect array( st.members ).len() - 1
		if ( others > 0 && server == "" )
		{
			if ( notReady == 0 )
				info.append( "All Ready" + ( leader ? ": you can start." : "." ) )
			else if ( leader )
				info.append( notReady + " Not Ready: you can start once they are." )
			else
				info.append( ( meReady ? "You're Ready. " : "Ready up so the leader can start. " ) + notReady + " Not Ready." )
		}
	}
	string update = PartyUp_UpdateNotice()
	if ( update != "" )
		info.append( update )
	if ( file.mode == "people" && st.steam )
	{
		array people = "people" in st ? expect array( st.people ) : []
		info = [
			"Favorites " + PartyUp_HubCount( st, "favoriteNames" ) + "  |  Muted " + PartyUp_HubCount( st, "mutedNames" ) + "  |  Blocked " + PartyUp_HubCount( st, "blockedNames" ),
			people.len() == 0 ? "No one yet: people you party with show up here." : "Click someone to invite them, or to favorite, mute or block.",
			"Invite All Recent brings back everyone from your last party.",
			"[MUTED]: muted in party chat only.",
			"Party members: click their name under Members."
		]
	}
	if ( file.mode == "person" && st.steam )
	{
		table ornull who = PartyUp_HubPerson( st, file.modeId )
		if ( who == null )
		{
			file.mode = "people"
		}
		else
		{
			expect table( who )
			info = [
				streamer ? "Player" : file.modeName,
				"Favorite " + PartyUp_YesNo( who.fav ) + "  |  Muted " + PartyUp_YesNo( who.muted ) + "  |  Blocked " + PartyUp_YesNo( who.blocked ),
				"Favorites can invite you even with Do Not Disturb.",
				"Blocked: no invites or party chat from them."
			]
		}
	}
	PartyUp_HubFill( file.infoLines, info )

	// ---- members (click for options)
	file.memberNames = []
	array<string> memberLabels
	array<int> readyStates // per member: 0 leader (no tag), 1 ready, 2 not ready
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
			string shown = ( streamer && name != me ) ? "Party member " + n : PartyUp_ShownMember( st, n - 1, name )
			if ( name == leaderName )
				shown += "  [Lead]"
			if ( name == me )
				shown += "  (you)"
			memberLabels.append( shown )
			// Tags only while the party is getting ready in the lobby, not during a match.
			readyStates.append( name == leaderName || st.server != "" ? 0 : ( isReady ? 1 : 2 ) )
		}
	}
	PartyUp_HubFill( file.memberButtons, memberLabels )
	foreach ( i, tag in file.readyTags )
	{
		int state = i < readyStates.len() ? readyStates[ i ] : 0
		if ( state == 0 )
		{
			Hud_Hide( tag )
			continue
		}
		Hud_SetText( tag, state == 1 ? "Ready" : "Not Ready" )
		if ( state == 1 )
			Hud_SetColor( tag, 90, 220, 110, 255 )
		else
			Hud_SetColor( tag, 235, 75, 75, 255 )
		Hud_Show( tag )
	}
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

// The Set Party Name button next to the name box (leader).
void function PartyUp_HubSetNameClicked( var button )
{
	string text = PartyUp_HubText()
	if ( text == "" )
	{
		PartyUp_HubNotice( "Type the party name in the box first, then click Set Party Name." )
	}
	else
	{
		PartyUp_HubRun( "name " + text )
		Hud_SetText( file.textBox, "" )
	}
	PartyUp_HubRender()
}

void function PartyUp_HubActionClicked( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	if ( index >= file.actions.len() )
		return
	string action = file.actions[ index ]
	string text = PartyUp_HubText()

	if ( file.mode != "main" )
	{
		PartyUp_HubSubmenuClicked( action )
		PartyUp_HubRender()
		return
	}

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
		case "rejoinmatch":
			// Member: same as /p follow. Leader: back to the last match (the party follows).
			PartyUp_RejoinMatch()
			PartyUp_HubRender()
			break
		case "ready":
			PartyUp_HubRun( "ready" )
			break
		case "unready":
			PartyUp_HubRun( "unready" )
			break
		case "people":
			file.peoplePage = 0
			file.mode = action
			break
		case "more":
			file.mode = action
			break
		case "host":
			PartyUp_HubRun( "host" )
			break
		case "hoststop":
			PartyUp_HubRun( "host stop" )
			break
		case "quick":
			file.mode = "quick"
			break
		case "name":
			if ( text == "" )
			{
				PartyUp_HubNotice( "Type the party name in the box at the top, then click Set Party Name." )
			}
			else
			{
				PartyUp_HubRun( "name " + text )
				Hud_SetText( file.textBox, "" )
			}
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
	file.mode = "member"
	file.modeName = name
	PartyUp_HubRender()
}

// ---------------------------------------------------------------- sub-lists in the Party column

string function PartyUp_HubModeTitle( bool streamer )
{
	switch ( file.mode )
	{
		case "quick":
			return "QUICK CHAT"
		case "member":
			return streamer ? "PARTY MEMBER" : file.modeName.toupper()
		case "people":
			return "PEOPLE"
		case "person":
			return streamer ? "PLAYER" : file.modeName.toupper()
		case "more":
			return "MORE"
	}
	return "PARTY"
}

void function PartyUp_HubSubmenu( array<string> labels, bool leader, bool streamer )
{
	PartyUp_HubAdd( labels, "back", "<  Back" )
	array<string> quick = PartyUp_QuickChat()
	switch ( file.mode )
	{
		case "quick":
			for ( int i = 0; i < quick.len(); i++ )
				PartyUp_HubAdd( labels, "q" + ( i + 1 ), quick[ i ] )
			break

		case "member":
		{
			table st = PartyUp_HubStatus()
			if ( leader )
			{
				PartyUp_HubAdd( labels, "lead", "Make Party Leader" )
				PartyUp_HubAdd( labels, "kick", "Remove from Party" )
			}
			bool muted = PartyUp_HubListHas( st, "mutedNames", file.modeName )
			bool fav = PartyUp_HubListHas( st, "favoriteNames", file.modeName )
			PartyUp_HubAdd( labels, muted ? "unmute" : "mute", muted ? "Unmute in Party Chat" : "Mute in Party Chat" )
			PartyUp_HubAdd( labels, fav ? "unfav" : "fav", fav ? "Remove from Favorites" : "Add to Favorites" )
			PartyUp_HubAdd( labels, "block", "Block" )
			break
		}

		case "people":
		{
			// Everyone you've favorited, muted or blocked, then recent players: click to change.
			table st = PartyUp_HubStatus()
			array people = "people" in st ? expect array( st.people ) : []
			int perPage = PEOPLE_PER_PAGE
			int pages = people.len() == 0 ? 1 : ( people.len() + perPage - 1 ) / perPage
			if ( file.peoplePage >= pages )
				file.peoplePage = pages - 1
			PartyUp_HubAdd( labels, "inviterecent", "Invite All Recent" )
			int first = file.peoplePage * perPage
			for ( int i = first; i < people.len() && i < first + perPage; i++ )
			{
				table who = expect table( people[ i ] )
				string shown = streamer ? "Player " + ( i + 1 ) : expect string( who.name )
				string tags = ( who.fav ? "  [FAV]" : "" ) + ( who.muted ? "  [MUTED]" : "" ) + ( who.blocked ? "  [BLOCKED]" : "" )
				if ( tags == "" && who.recent )
					tags = "  (recent)"
				PartyUp_HubAdd( labels, "p" + i, shown + tags )
			}
			if ( pages > 1 )
				PartyUp_HubAdd( labels, "page", "More people  (page " + ( file.peoplePage + 1 ) + " of " + pages + ")  >" )
			break
		}

		case "person":
		{
			table st = PartyUp_HubStatus()
			table ornull who = PartyUp_HubPerson( st, file.modeId )
			if ( who != null )
			{
				expect table( who )
				if ( "member" in who && who.member )
					PartyUp_HubAdd( labels, "none", "In your party" )
				else if ( !who.blocked )
					PartyUp_HubAdd( labels, "invite", "Invite to Party" )
				PartyUp_HubAdd( labels, who.fav ? "unfav" : "fav", who.fav ? "Remove from Favorites" : "Add to Favorites" )
				PartyUp_HubAdd( labels, who.muted ? "unmute" : "mute", who.muted ? "Unmute in Party Chat" : "Mute in Party Chat" )
				PartyUp_HubAdd( labels, who.blocked ? "unblock" : "block", who.blocked ? "Unblock" : "Block" )
			}
			break
		}

		case "more":
			PartyUp_HubAdd( labels, "netcheck", file.netPending ? "Checking your network..." : "Check My Network (can I host?)" )
			PartyUp_HubAdd( labels, "diag", "Diagnostics" )
			PartyUp_HubAdd( labels, "update", "Check for Updates" )
			PartyUp_HubAdd( labels, "keys", "Key Bind Tips" )
			PartyUp_HubAdd( labels, "help", "All Chat Commands" )
			break
	}
}

void function PartyUp_HubSubmenuClicked( string action )
{
	if ( action == "back" )
	{
		file.mode = file.mode == "person" ? "people" : "main"
		return
	}

	switch ( file.mode )
	{
		case "quick":
			PartyUp_HubRun( "q " + action.slice( 1 ) )
			file.mode = "main"
			return

		case "member":
			PartyUp_HubRun( action + " " + file.modeName )
			if ( action == "lead" || action == "kick" || action == "block" )
				file.mode = "main"
			return

		case "people":
			if ( action == "inviterecent" )
			{
				PartyUp_HubRun( "inviterecent" )
				return
			}
			if ( action == "page" )
			{
				file.peoplePage++
				table st = PartyUp_HubStatus()
				array people = "people" in st ? expect array( st.people ) : []
				if ( file.peoplePage * PEOPLE_PER_PAGE >= people.len() )
					file.peoplePage = 0
				return
			}
			if ( action.find( "p" ) == 0 )
			{
				int index = action.slice( 1 ).tointeger()
				table st = PartyUp_HubStatus()
				array people = "people" in st ? expect array( st.people ) : []
				if ( index < people.len() )
				{
					table who = expect table( people[ index ] )
					file.modeId = expect string( who.id )
					file.modeName = expect string( who.name )
					file.mode = "person"
				}
			}
			return

		case "person":
			if ( action == "none" )
				return
			if ( action == "invite" )
			{
				PU_HubInviteUser( file.modeId )
				file.mode = "people"
				return
			}
			// By Steam ID ("#..."), so it works for anyone on the list, friend or not.
			PartyUp_HubRun( action + " #" + file.modeId )
			return

		case "more":
			switch ( action )
			{
				case "netcheck":
					if ( !file.netPending )
					{
						table st = PartyUp_HubStatus()
						file.netRunsBefore = "netRuns" in st ? st.netRuns : 0
						file.netPending = true
						PartyUp_HubRun( "netcheck" )
					}
					break
				case "diag":
					PartyUp_HubLinesDialog( "DIAGNOSTICS", PartyUp_DiagLines() )
					break
				case "update":
					PartyUp_HubRun( "update" )
					break
				case "keys":
					PartyUp_HubLinesDialog( "KEY BINDS", PartyUp_KeyLines() )
					break
				case "help":
					PartyUp_HubLinesDialog( "CHAT COMMANDS", PartyUp_HelpLines() )
					break
			}
			return
	}
}

int function PartyUp_HubCount( table st, string key )
{
	return key in st ? expect array( st[ key ] ).len() : 0
}

bool function PartyUp_HubListHas( table st, string key, string name )
{
	if ( !( key in st ) )
		return false
	foreach ( item in expect array( st[ key ] ) )
	{
		if ( expect string( item ) == name )
			return true
	}
	return false
}

// The People list entry for a Steam ID, or null.
table ornull function PartyUp_HubPerson( table st, string id )
{
	if ( !( "people" in st ) )
		return null
	foreach ( item in expect array( st.people ) )
	{
		table who = expect table( item )
		if ( who.id == id )
			return who
	}
	return null
}

string function PartyUp_YesNo( var value )
{
	return value ? "yes" : "no"
}

void function PartyUp_HubLinesDialog( string header, array<string> lines )
{
	DialogData dialogData
	dialogData.header = header
	dialogData.message = PU_HubJoin( lines, "\n" )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

string function PartyUp_HubHostLine( table st, bool leader )
{
	if ( leader )
	{
		string mode = "hostMode" in st ? expect string( st.hostMode ) : ""
		if ( mode == "relay" )
			return "Hosting a private match (party members only)" + ( "relayStats" in st && st.relayStats != "" ? "  [" + expect string( st.relayStats ) + "]" : "" )
		return ""
	}
	string kind = "hostKind" in st ? expect string( st.hostKind ) : ""
	if ( kind == "relay" )
		return "Leader is hosting a private match" + ( "tunnelUp" in st && st.tunnelUp ? " (connected)" : "" ) + ( "relayStats" in st && st.relayStats != "" ? "  [" + expect string( st.relayStats ) + "]" : "" )
	return ""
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

void function PU_HubInviteUser( string steamId )
{
	#if PARTYUP
		PartyUp_InviteUser( steamId )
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
