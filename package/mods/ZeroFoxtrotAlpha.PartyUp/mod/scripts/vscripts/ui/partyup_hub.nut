untyped
// The Party page: what you can do on the left, the party as callsign cards on the right. An empty
// place invites a friend; a member's card opens what you can do with them.

global function PartyUp_AddHubMenu
global function PartyUp_HubNotice
global function PartyUp_HubOpened
global function PartyUp_HubRender

const int HUB_SLOTS = 8
const float HUB_REFRESH = 0.5
const int INFO_LARGE = 4 // things to say at once in the Large Layout
const int INFO_WIDTH = 86 // letters that fit in one line of the normal one
const int INFO_CLOSER = 17 // how much closer the second half of a long one is, of the 49 between two of them
const float ROWS_MOVED = 0.6   // clicks on a row that wasn't there a moment ago don't count
const float PAGE_CHANGED = 0.2 // a double click counts once

struct HubAction
{
	string id
	string label
	string help
	bool locked
}

struct HubSlot
{
	var card
	var name
	var state
	var focus
	string shownCard = "\x01"
}

struct
{
	var menu
	var title
	var description
	var partyLabel
	array<var> actionButtons
	array<var> infoLines
	array<HubSlot> slots

	array<HubAction> actions
	int actionPage = 0 // when there are more than fit
	// The rows as they were before the last change, and how long clicks still count for those.
	array<string> before
	float movedUntil = 0.0
	string drawnMode = ""
	// "main", or a list you got to from there: "member", "guest", "people", "person" or "tools".
	string mode = "main"
	string modeId = ""   // person and member: their Steam ID. guest: "<Steam ID>/<player>" of whose couch it is
	string modeName = "" // member, guest and person
	int peoplePage = 0
	bool open = false // still true while another page is on top of this one
	string lastNotice = ""
	string shownHelp = ""
	// Waiting for the network check to finish, to show its result.
	bool netPending = false
	var netRunsBefore = 0
	bool jamPending = false
	var jamMissesBefore = 0
} file

void function PartyUp_AddHubMenu()
{
	PartyUp_AddMenu( "PartyUpHubMenu", $"resource/ui/menus/partyup_hub.menu", $"resource/ui/menus/partyup_hub_large.menu", PartyUp_InitHubMenu )
}

void function PartyUp_InitHubMenu()
{
	RegisterSignal( "PartyUpHubClosed" )
	file.menu = GetMenu( "PartyUpHubMenu" )
	file.title = Hud_GetChild( file.menu, "Title" )
	file.description = Hud_GetChild( file.menu, "Description" )
	file.partyLabel = Hud_GetChild( file.menu, "LblParty" )
	file.shownHelp = "\x01"

	file.actionButtons = []
	for ( int i = 0; i < PartyUp_CountRows( file.menu, "BtnAction" ); i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnAction" + i )
		file.actionButtons.append( button )
		PartyUp_OnButton( button, UIE_CLICK, PartyUp_HubActionClicked )
		PartyUp_OnButton( button, UIE_GET_FOCUS, PartyUp_HubActionFocused )
	}
	file.infoLines = []
	for ( int i = 0; i < PartyUp_CountRows( file.menu, "LblInfo" ); i++ )
		file.infoLines.append( Hud_GetChild( file.menu, "LblInfo" + i ) )
	file.slots = []
	for ( int i = 0; i < HUB_SLOTS; i++ )
	{
		HubSlot slot
		slot.card = Hud_GetChild( file.menu, "SlotCard" + i )
		slot.name = Hud_GetChild( file.menu, "SlotName" + i )
		slot.state = Hud_GetChild( file.menu, "SlotState" + i )
		slot.focus = Hud_GetChild( file.menu, "SlotFocus" + i )
		file.slots.append( slot )
		var button = Hud_GetChild( file.menu, "BtnSlot" + i )
		PartyUp_OnButton( button, UIE_CLICK, PartyUp_HubSlotClicked )
		PartyUp_OnButton( button, UIE_GET_FOCUS, PartyUp_HubSlotFocused )
		PartyUp_OnButton( button, UIE_LOSE_FOCUS, PartyUp_HubSlotUnfocused )
		Hud_SetEnabled( button, PU_Complete() )
	}

	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_HubOpened )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_CLOSE, PartyUp_HubClosed )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_NAVIGATE_BACK, PartyUp_HubBack )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	PartyUp_Footer( file.menu, BUTTON_Y, Localize( "#PU_HUB_Y_BUTTON_INVITE_FRIENDS" ), Localize( "#PU_INVITE_FRIENDS" ), PartyUp_OpenInvitePage, PU_Complete )
}

void function PartyUp_HubOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	// Also called when you come back from a page opened from here: stay in the list you were in.
	if ( file.open )
	{
		PartyUp_HubRender()
		return
	}
	file.open = true
	PartyUp_HubSetMode( "main" )
	thread PartyUp_HubRefresh()
}

void function PartyUp_HubClosed()
{
	file.open = false
	Signal( uiGlobal.signalDummy, "PartyUpHubClosed" )
}

// Back leaves the list you're in first, then the page.
void function PartyUp_HubBack()
{
	if ( file.mode == "main" )
		CloseActiveMenu( true )
	else
		PartyUp_HubSetMode( file.mode == "person" ? "people" : "main" )
}

void function PartyUp_HubRefresh()
{
	EndSignal( uiGlobal.signalDummy, "PartyUpHubClosed" )
	for ( ;; )
	{
		wait HUB_REFRESH
		if ( uiGlobal.activeMenu == file.menu )
			PartyUp_HubRender()
	}
}

void function PartyUp_HubSetMode( string mode )
{
	file.mode = mode
	file.actionPage = 0
	PartyUp_HubRender()
	Hud_SetFocused( file.actionButtons[ 0 ] )
	PartyUp_HubActionFocused( file.actionButtons[ 0 ] )
}

// Every party notice comes through here, so the page can show the latest one.
void function PartyUp_HubNotice( string text )
{
	file.lastNotice = text
}

// ---------------------------------------------------------------- drawing

void function PartyUp_HubRender()
{
	table st = PartyUp_GetStatus()

	if ( file.netPending && st.netRuns != file.netRunsBefore )
	{
		file.netPending = false
		array<string> lines
		foreach ( line in expect array( st.netLines ) )
			lines.append( expect string( line ) )
		PartyUp_HubDialog( Localize( "#PU_HUB_NETWORK_CHECK" ), lines )
	}

	if ( file.jamPending && PartyUp_ListText( st, "jams", PartyUp_MyIndex( st ) ) != "" )
		file.jamPending = false
	else if ( file.jamPending && st.jamMisses != file.jamMissesBefore )
	{
		file.jamPending = false
		PartyUp_HubJamHelp()
	}

	// Lists that went away: the member left, or Steam did.
	if ( file.mode == "member" && PartyUp_HubPicked( st ) == -1 )
		file.mode = "main"
	if ( file.mode == "guest" && PartyUp_HubGuest( st ) == null )
		file.mode = "main"
	if ( file.mode == "person" && PartyUp_HubPerson( st, file.modeId ) == null )
		file.mode = "people"
	if ( !st.steam && file.mode != "tools" )
		file.mode = "main"

	PartyUp_HubDrawActions( st )
	PartyUp_HubDrawParty( st )

	PartyUp_HubDrawInfo( PartyUp_HubInfo( st ) )
}

// What's too long for one line goes on in the next.
void function PartyUp_HubDrawInfo( array<string> info )
{
	if ( file.infoLines.len() > 1 )
	{
		// One line each here, so a long one goes on in the next, as long as there's room.
		int spare = file.infoLines.len() - info.len()
		array<string> rows
		array<int> second // the rows that go on with the one above
		foreach ( text in info )
		{
			while ( spare > 0 && text.len() > INFO_WIDTH )
			{
				int cut = INFO_WIDTH
				while ( cut > INFO_WIDTH / 2 && text.slice( cut, cut + 1 ) != " " )
					cut--
				if ( text.slice( cut, cut + 1 ) != " " )
					break
				rows.append( text.slice( 0, cut ) )
				second.append( rows.len() )
				text = text.slice( cut + 1 )
				spare--
			}
			rows.append( text )
		}
		int up = 0
		foreach ( i, line in file.infoLines )
		{
			if ( second.contains( i ) )
				up += INFO_CLOSER
			Hud_SetText( line, i < rows.len() ? rows[ i ] : "" )
			Hud_SetY( line, Hud_GetBaseY( line ) - int( ContentScaledY( up ) ) )
		}
		return
	}
	// The Large Layout has one text for all of it, that breaks long lines.
	string all = ""
	foreach ( line in info )
		all += ( all == "" ? "" : "\n" ) + line
	Hud_SetText( file.infoLines[ 0 ], all )
}

void function PartyUp_HubDrawActions( table st )
{
	bool streamer = GetConVarBool( "party_streamer" )
	string title = Localize( "#PU_PARTY" )
	if ( file.mode == "people" )
		title = Localize( "#PU_HUB_RECENT_PLAYERS" )
	else if ( file.mode == "tools" )
		title = Localize( "#PU_HUB_HELP_AND_TOOLS" )
	else if ( file.mode != "main" )
		title = streamer ? Localize( "#PU_PILOT" ) : file.modeName
	Hud_SetText( file.title, title )

	var focused = GetFocus()
	string focusedId = ""
	array<string> before = []
	foreach ( i, action in file.actions )
	{
		before.append( action.id )
		if ( i < file.actionButtons.len() && file.actionButtons[ i ] == focused )
			focusedId = action.id
	}
	file.actions = []
	switch ( file.mode )
	{
		case "main":
			PartyUp_HubMainActions( st )
			break
		case "member":
			PartyUp_HubMemberActions( st )
			break
		case "guest":
			PartyUp_HubAdd( "goback", Localize( "#PU_HUB_BACK" ), Localize( "#PU_HUB_BACK_TO_THE_PARTY" ) )
			PartyUp_HubAdd( "kickguest", Localize( "#PU_HUB_REMOVE_FROM_PARTY" ), Localize( "#PU_HUB_THEY_CAN_SIT_DOWN_AGAIN" ) )
			break
		case "people":
			PartyUp_HubPeopleActions( st, streamer )
			break
		case "person":
			PartyUp_HubPersonActions( st )
			break
		case "tools":
			PartyUp_HubToolActions( st )
			break
	}
	if ( file.actions.len() > file.actionButtons.len() )
		PartyUp_HubOnePage()

	foreach ( i, button in file.actionButtons )
	{
		bool used = i < file.actions.len()
		PartyUp_ShowButton( button, used, used ? file.actions[ i ].label : "" )
		Hud_SetVisible( Hud_GetChild( file.menu, "DimAction" + i ), used && file.actions[ i ].locked )
	}
	PartyUp_HubKeepPlace( before, focused, focusedId )
}

// More than fit: the last row shows the rest.
void function PartyUp_HubOnePage()
{
	int rows = file.actionButtons.len() - 1
	int pages = ( file.actions.len() + rows - 1 ) / rows
	file.actionPage = file.actionPage % pages
	int first = file.actionPage * rows
	file.actions = file.actions.slice( first, minint( first + rows, file.actions.len() ) )
	PartyUp_HubAdd( "more", Localize( "#PU_HUB_MORE", ( file.actionPage + 1 ), pages ), Localize( "#PU_HUB_SHOWS_THE_REST_OF_THE" ) )
}

// Rows come and go while the page is open (someone asks to join, a match to go back to). The
// highlight stays on what it was on, and the help says what's highlighted.
void function PartyUp_HubKeepPlace( array<string> before, var focused, string focusedId )
{
	bool sameMode = file.drawnMode == file.mode
	file.drawnMode = file.mode
	bool moved = before.len() > 0 && before.len() != file.actions.len()
	int at = -1
	foreach ( i, action in file.actions )
	{
		moved = moved || ( i < before.len() && before[ i ] != action.id )
		if ( action.id == focusedId )
			at = i
	}
	if ( moved )
	{
		file.before = before
		file.movedUntil = Time() + ( sameMode ? ROWS_MOVED : PAGE_CHANGED )
	}
	if ( sameMode && at != -1 && at < file.actionButtons.len() && file.actionButtons[ at ] != focused )
	{
		Hud_SetFocused( file.actionButtons[ at ] )
		focused = file.actionButtons[ at ]
	}
	foreach ( button in file.actionButtons )
	{
		if ( button == focused )
			PartyUp_HubActionFocused( button )
	}
}

void function PartyUp_HubAdd( string id, string label, string help, bool locked = false )
{
	HubAction action
	action.id = id
	action.label = label
	action.help = help
	action.locked = locked
	file.actions.append( action )
}

void function PartyUp_HubMainActions( table st )
{
	if ( !PU_Complete() ) // nothing here would do anything
		return
	bool inMatch = IsConnected() && !IsLobby()
	bool streamer = GetConVarBool( "party_streamer" )
	if ( !st.steam )
	{
		PartyUp_HubAdd( "none", Localize( "#PU_HUB_CONNECTING_TO_STEAM" ), Localize( "#PU_HUB_PARTIES_RUN_OVER_STEAM_START" ), true )
	}
	else if ( !st.inParty )
	{
		if ( st.invite != "" )
			PartyUp_HubAdd( "accept", streamer ? Localize( "#PU_HUB_JOIN_YOUR_FRIENDS_PARTY" ) : Localize( "#PU_HUB_JOIN_S_PARTY", st.invite ), Localize( "#PU_HUB_ACCEPT_THE_INVITE_AND_JOIN" ) )
		PartyUp_HubAdd( "invite", Localize( "#PU_INVITE_FRIENDS" ), Localize( "#PU_HUB_PICK_FROM_YOUR_STEAM_FRIENDS" ) )
		PartyUp_HubAdd( "create", Localize( "#PU_HUB_CREATE_PARTY" ), Localize( "#PU_HUB_START_A_PARTY_OF_YOUR" ) )
		PartyUp_HubAdd( "rejoin", Localize( "#PU_HUB_REJOIN_LAST_PARTY" ), Localize( "#PU_HUB_GO_BACK_TO_THE_PARTY" ) )
		PartyUp_HubAdd( "find", Localize( "#PU_HUB_FIND_A_SERVER" ), Localize( "#PU_HUB_JOINS_THE_BUSIEST_SERVER_WITH" ) )
	}
	else
	{
		if ( st.discordAsk != "" )
			PartyUp_HubAdd( "letin", streamer ? Localize( "#PU_HUB_LET_SOMEONE_IN" ) : Localize( "#PU_HUB_LET_IN", st.discordAsk ), Localize( "#PU_HUB_THEY_ASKED_TO_JOIN_FROM" ) )
		bool waiting = PartyUp_WaitingForReady()
		string notReady = waiting ? "\n\n" + Localize( "#PU_HUB_YOU_CAN_START_ONCE_EVERYONE" ) : ""
		if ( st.leader )
		{
			string again = PartyUp_LeaderRejoinLabel( st )
			bool newcomers = again != "" && PartyUp_RejoinNotReady().len() > 0
			if ( again != "" )
				PartyUp_HubAdd( "back", again, newcomers ? Localize( "#PU_HUB_BACK_TO_THE_MATCH_YOU" )
					: Localize( "#PU_HUB_BACK_TO_THE_MATCH_YOU_JUST_LEFT_YOUR_PAR" ), newcomers )
			bool own = PartyUp_InOwnMatch() && !IsSingleplayer()
			if ( st.hostMode == "" && ( !inMatch || own ) )
			{
				bool hostWaiting = PartyUp_HostNotReady().len() > 0
				PartyUp_HubAdd( "host", Localize( "#PU_HUB_HOST_PRIVATE_MATCH" ), ( own ? Localize( "#PU_HUB_OPENS_THE_PRIVATE_MATCH_YOURE" )
					: Localize( "#PU_HUB_A_PRIVATE_MATCH_FOR_YOUR" ) )
					+ ( hostWaiting ? "\n\n" + Localize( "#PU_HUB_YOU_CAN_START_ONCE_EVERYONE" ) : "" ), hostWaiting )
			}
			if ( !inMatch )
			{
				PartyUp_HubAdd( "find", Localize( "#PU_HUB_FIND_A_SERVER" ), Localize( "#PU_HUB_JOINS_THE_BUSIEST_SERVER_WITH_ROOM_FOR_T", notReady ), waiting )
				PartyUp_HubAdd( "servers", Localize( "#PU_HUB_BROWSE_SERVERS" ), Localize( "#PU_HUB_EVERY_SERVER_WITH_ROOM_FOR", notReady ), waiting )
			}
		}
		else
		{
			if ( inMatch && PartyUp_IsJoining() )
				PartyUp_HubAdd( "stay", Localize( "#PU_STAY_HERE" ), Localize( "#PU_HUB_THE_PARTY_GOES_ON_WITHOUT" ) )
			if ( PartyUp_SyncOffered() != "" && PartyUp_CanRejoinLeader( st ) )
				PartyUp_HubAdd( "sync", Localize( "#PU_SYNC_AND_JOIN" ), Localize( "#PU_HUB_GETS_THE_MODS_THE_LEADERS", PartyUp_SyncOffered() ) )
			else if ( PartyUp_CanRejoinLeader( st ) )
				PartyUp_HubAdd( "back", Localize( "#PU_HUB_REJOIN_THE_LEADERS_MATCH" ), Localize( "#PU_HUB_GO_TO_THE_MATCH_YOUR" ) )
			// In the leader's private lobby there's nothing left to be ready for.
			bool there = !inMatch && PartyUp_LeaderHosts( st ) && PartyUp_InTheirMatch()
			if ( st.meReady && !there )
				PartyUp_HubAdd( "unready", Localize( "#PU_HUB_NOT_READY" ), Localize( "#PU_HUB_TAKE_BACK_YOUR_READY_THE" ) )
			else if ( inMatch )
				PartyUp_HubAdd( "ready", Localize( "#PU_HUB_READY_UP_FOR_THE_NEXT" ), Localize( "#PU_HUB_THE_LEADER_CAN_TAKE_THE" ) )
			else if ( !there )
				PartyUp_HubAdd( "ready", Localize( "#PU_READY_UP" ), Localize( "#PU_HUB_TELL_THE_LEADER_YOURE_GOOD" ) )
		}
		if ( inMatch )
			PartyUp_HubAdd( "wheel", Localize( "#PU_HUB_QUICK_CHAT" ), PartyUp_Hint( Localize( "#PU_HUB_SEND_THE_PARTY_A_QUICK" ),
				GetConVarBool( "party_dpad" ) ? Localize( "#PU_HUB_SEND_THE_PARTY_A_QUICK_LINE_OR_TYPE_YOUR" ) : Localize( "#PU_HUB_SEND_THE_PARTY_A_QUICK_LINE_OR_TYPE_YOUR_2" ) ) )
		else if ( PartyUp_InPrivateLobby() )
			PartyUp_HubAdd( "switch", Localize( "#PU_HUB_SWITCH_TEAMS" ), Localize( "#PU_HUB_MOVE_TO_THE_OTHER_TEAM" ) )
		PartyUp_HubAdd( "invite", Localize( "#PU_INVITE_FRIENDS" ), Localize( "#PU_HUB_PICK_FROM_YOUR_STEAM_FRIENDS_2" ) )
		PartyUp_HubJamAction( st )
	}
	if ( st.steam )
		PartyUp_HubAdd( "people", Localize( "#PU_HUB_RECENT_PLAYERS" ), Localize( "#PU_HUB_PEOPLE_YOUVE_PARTIED_WITH_INVITE" ) )
	PartyUp_HubAdd( "voice", Localize( "#PU_VOICE_CHAT_2", PartyUp_VoiceMode() ), Localize( "#PU_HUB_YOUR_MICROPHONE_AND_OUTPUT_HOW" ) )
	PartyUp_HubAdd( "settings", Localize( "#PU_HUB_PARTY_SETTINGS" ), Localize( "#PU_HUB_FOLLOWING_THE_IN_MATCH_PARTY" ) )
	PartyUp_HubAdd( "tools", Localize( "#PU_HUB_HELP_AND_TOOLS" ), Localize( "#PU_HUB_KEY_BINDINGS_CHAT_COMMANDS_AND" ) )
	if ( st.inParty == true && st.leader == true && st.hostMode != "" )
		PartyUp_HubAdd( "hoststop", Localize( "#PU_HUB_STOP_HOSTING" ), Localize( "#PU_HUB_ENDS_YOUR_PRIVATE_MATCH_FOR" ) )
	if ( st.inParty )
		PartyUp_HubAdd( "leave", Localize( "#PU_HUB_LEAVE_PARTY" ), st.leader ? Localize( "#PU_HUB_LEAVE_THE_PARTY_SOMEONE_ELSE" ) : Localize( "#PU_HUB_LEAVE_THE_PARTY_YOU_STAY" ) )
}

// Share your own Jam, stop sharing it, or join the one somebody else is sharing.
void function PartyUp_HubJamAction( table st )
{
	int me = PartyUp_MyIndex( st )
	if ( PartyUp_ListText( st, "jams", me ) != "" )
	{
		PartyUp_HubAdd( "stopjam", Localize( "#PU_HUB_STOP_SHARING_JAM" ), Localize( "#PU_HUB_TAKES_THE_JOIN_BUTTON_AWAY" ) )
		return
	}
	int sharer = PartyUp_HubJamSharer( st )
	if ( sharer == -1 )
		PartyUp_HubAdd( "sharejam", Localize( "#PU_HUB_SHARE_SPOTIFY_JAM" ), Localize( "#PU_HUB_LISTEN_TO_MUSIC_TOGETHER_COPY" ) )
	else
		PartyUp_HubAdd( "joinjam", Localize( "#PU_HUB_JOIN_S_JAM", PartyUp_ShownMember( st, sharer ) ), Localize( "#PU_HUB_OPENS_THEIR_SPOTIFY_JAM_SO" ) )
}

string function PartyUp_HubJamInfo( table st )
{
	if ( PartyUp_ListText( st, "jams", PartyUp_MyIndex( st ) ) != "" )
	{
		return expect array( st.members ).len() == 1 ? Localize( "#PU_HUB_YOURE_SHARING_YOUR_SPOTIFY_JAM" )
			: Localize( "#PU_HUB_YOURE_SHARING_YOUR_SPOTIFY_JAM_THE_OTHER" )
	}
	int sharer = PartyUp_HubJamSharer( st )
	return sharer == -1 ? "" : Localize( "#PU_HUB_IS_SHARING_A_SPOTIFY_JAM", PartyUp_ShownMember( st, sharer ) )
}

int function PartyUp_HubJamSharer( table st )
{
	int count = expect array( st.members ).len()
	for ( int i = 0; i < count; i++ )
	{
		if ( PartyUp_ListText( st, "jams", i ) != "" )
			return i
	}
	return -1
}

void function PartyUp_HubShareJam()
{
	file.jamPending = true
	file.jamMissesBefore = PartyUp_GetStatus().jamMisses
	PU_Command( "JAM", "copied" )
}

void function PartyUp_HubJamHelp()
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_HUB_COPY_YOUR_JAM_LINK_FIRST" )
	dialogData.message = Localize( "#PU_HUB_1_IN_SPOTIFY_START_A" )
	AddDialogButton( dialogData, Localize( "#PU_HUB_TRY_AGAIN" ), PartyUp_HubShareJam )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

void function PartyUp_HubOpenJam( string link )
{
	if ( link != "" )
		LaunchExternalWebBrowser( link, WEBBROWSER_FLAG_MUTEGAME )
}

void function PartyUp_HubMemberActions( table st )
{
	int index = PartyUp_HubPicked( st )
	PartyUp_HubAdd( "goback", Localize( "#PU_HUB_BACK" ), Localize( "#PU_HUB_BACK_TO_THE_PARTY" ) )
	if ( st.leader )
	{
		PartyUp_HubAdd( "lead", Localize( "#PU_HUB_MAKE_PARTY_LEADER" ), Localize( "#PU_HUB_THEY_PICK_THE_MATCHES_FROM" ) )
		PartyUp_HubAdd( "kick", Localize( "#PU_HUB_REMOVE_FROM_PARTY" ), Localize( "#PU_HUB_THEY_CAN_BE_INVITED_AGAIN" ) )
	}
	if ( PartyUp_ListText( st, "jams", index ) != "" )
		PartyUp_HubAdd( "jam", Localize( "#PU_HUB_JOIN_SPOTIFY_JAM" ), Localize( "#PU_HUB_OPENS_THEIR_SPOTIFY_JAM_LINK" ) )
	PartyUp_HubListActions( PartyUp_HubListHas( st, "favoriteNames", file.modeName ), PartyUp_HubListHas( st, "mutedNames", file.modeName ), false )
}

void function PartyUp_HubPeopleActions( table st, bool streamer )
{
	array people = expect array( st.people )
	int each = file.actionButtons.len() - 4
	int pages = maxint( ( people.len() + each - 1 ) / each, 1 )
	file.peoplePage = file.peoplePage % pages
	PartyUp_HubAdd( "goback", Localize( "#PU_HUB_BACK" ), Localize( "#PU_HUB_BACK_TO_THE_PARTY_PAGE" ) )
	PartyUp_HubAdd( "inviterecent", Localize( "#PU_INVITE_YOUR_LAST_PARTY" ), Localize( "#PU_HUB_INVITES_EVERYONE_FROM_THE_LAST" ), people.len() == 0 )
	int first = file.peoplePage * each
	for ( int i = first; i < people.len() && i < first + each; i++ )
	{
		table who = expect table( people[ i ] )
		string name = streamer ? Localize( "#PU_PILOT_2", ( i + 1 ) ) : expect string( who.name )
		string tag = who.blocked ? "  " + Localize( "#PU_HUB_BLOCKED" ) : ( who.muted ? "  " + Localize( "#PU_HUB_MUTED" ) : ( who.fav ? "  " + Localize( "#PU_HUB_FAVORITE" ) : "" ) )
		PartyUp_HubAdd( "person " + i, name + tag, streamer ? Localize( "#PU_HUB_INVITE_THEM_OR_FAVORITE_MUTE" ) : Localize( "#PU_HUB_INVITE_OR_FAVORITE_MUTE_OR", name ) )
	}
	if ( pages > 1 )
		PartyUp_HubAdd( "page", Localize( "#PU_HUB_MORE_PLAYERS", ( file.peoplePage + 1 ), pages ), Localize( "#PU_HUB_SHOWS_THE_NEXT_PLAYERS" ) )
}

void function PartyUp_HubPersonActions( table st )
{
	table who = expect table( PartyUp_HubPerson( st, file.modeId ) )
	PartyUp_HubAdd( "goback", Localize( "#PU_HUB_BACK" ), Localize( "#PU_HUB_BACK_TO_RECENT_PLAYERS" ) )
	if ( who.member )
		PartyUp_HubAdd( "none", Localize( "#PU_IN_YOUR_PARTY" ), Localize( "#PU_HUB_THEYRE_ALREADY_HERE" ), true )
	else if ( !who.blocked )
		PartyUp_HubAdd( "inviteone", Localize( "#PU_HUB_INVITE_TO_PARTY" ), Localize( "#PU_HUB_THEY_GET_THE_INVITE_IN" ) )
	PartyUp_HubListActions( expect bool( who.fav ), expect bool( who.muted ), expect bool( who.blocked ) )
}

void function PartyUp_HubListActions( bool fav, bool muted, bool blocked )
{
	PartyUp_HubAdd( fav ? "unfav" : "fav", fav ? Localize( "#PU_HUB_REMOVE_FROM_FAVORITES" ) : Localize( "#PU_HUB_ADD_TO_FAVORITES" ), Localize( "#PU_HUB_FAVORITES_CAN_INVITE_YOU_WHILE" ) )
	PartyUp_HubAdd( muted ? "unmute" : "mute", muted ? Localize( "#PU_HUB_UNMUTE" ) : Localize( "#PU_MUTE" ), Localize( "#PU_HUB_YOU_WONT_SEE_THEIR_PARTY" ) )
	PartyUp_HubAdd( blocked ? "unblock" : "block", blocked ? Localize( "#PU_HUB_UNBLOCK" ) : Localize( "#PU_HUB_BLOCK" ), Localize( "#PU_HUB_NO_INVITES_PARTY_CHAT_OR" ) )
}

void function PartyUp_HubToolActions( table st )
{
	PartyUp_HubAdd( "goback", Localize( "#PU_HUB_BACK" ), Localize( "#PU_HUB_BACK_TO_THE_PARTY_PAGE" ) )
	PartyUp_HubAdd( "keys", Localize( "#PU_KEY_BINDINGS" ), Localize( "#PU_HUB_PUSH_TO_TALK_QUICK_CHAT" ) )
	PartyUp_HubAdd( "help", Localize( "#PU_HUB_CHAT_COMMANDS" ), Localize( "#PU_HUB_EVERYTHING_HERE_ALSO_WORKS_FROM" ) )
	PartyUp_HubAdd( "netcheck", file.netPending ? Localize( "#PU_HUB_CHECKING" ) : Localize( "#PU_HUB_NETWORK_CHECK_2" ), Localize( "#PU_HUB_CHECKS_THAT_YOUR_PC_CAN" ), file.netPending || !st.steam )
	PartyUp_HubAdd( "update", Localize( "#PU_HUB_CHECK_FOR_UPDATES" ), Localize( "#PU_HUB_LOOKS_FOR_A_NEWER_PARTYUP" ) )
	if ( PartyUp_HasManager() )
		PartyUp_HubAdd( "manager", PartyUp_UpdateNotice() == "" || !PU_Command( "MANAGERUPDATES" ) ? Localize( "#PU_HUB_PARTYUP_MANAGER" ) : Localize( "#PU_HUB_UPDATE_IN_PARTYUP_MANAGER" ), Localize( "#PU_HUB_OPENS_THE_PARTYUP_MANAGER_ON" ) )
	PartyUp_HubAdd( "diag", Localize( "#PU_HUB_DIAGNOSTICS" ), Localize( "#PU_HUB_WHAT_PARTYUP_SEES_RIGHT_NOW" ) )
}

// ---------------------------------------------------------------- the cards

// Whoever sits next to a member (split screen) has a card after everybody's. Which one that is, or null.
table ornull function PartyUp_HubGuestAt( table st, int index )
{
	array couches = expect array( st.couchList )
	int at = index - expect array( st.members ).len()
	if ( at < 0 || at >= couches.len() )
		return null
	return expect table( couches[ at ] )
}

string function PartyUp_HubGuestId( table st, table guest )
{
	return PartyUp_ListText( st, "ids", expect int( guest.member ) ) + "/" + guest.player
}

table ornull function PartyUp_HubGuest( table st )
{
	foreach ( entry in expect array( st.couchList ) )
	{
		table guest = expect table( entry )
		if ( PartyUp_HubGuestId( st, guest ) == file.modeId )
			return guest
	}
	return null
}

void function PartyUp_HubDrawParty( table st )
{
	array members = expect array( st.members )
	string name = expect string( st.partyName )
	Hud_SetText( file.partyLabel, st.inParty ? ( name != "" ? name : Localize( "#PU_HUB_YOUR_PARTY" ) ) + "   " + st.peopleCount + "/8" : Localize( "#PU_HUB_YOUR_PARTY" ) )

	foreach ( i, slot in file.slots )
	{
		bool here = st.inParty == true && i < members.len()
		table ornull guest = PartyUp_HubGuestAt( st, i )
		if ( guest != null )
		{
			expect table( guest )
			PartyUp_HubDrawCard( slot, PartyUp_ShownGuest( st, guest ), "" )
			Hud_SetText( slot.state, Localize( "#PU_HUB_NEXT_TO", PartyUp_ShownMember( st, expect int( guest.member ) ) ) )
			Hud_SetColor( slot.state, 192, 192, 192, 255 )
			continue
		}
		PartyUp_HubDrawCard( slot, here ? PartyUp_ShownMember( st, i ) : "", here ? PartyUp_ListText( st, "cards", i ) : "" )
		if ( !here )
		{
			Hud_SetText( slot.state, st.steam ? Localize( "#PU_HUB_INVITE" ) : "" )
			Hud_SetColor( slot.state, 216, 216, 216, 255 )
			continue
		}
		array<int> color = [ 192, 192, 192 ]
		string state = PartyUp_HubState( st, i, color )
		Hud_SetText( slot.state, state )
		Hud_SetColor( slot.state, color[ 0 ], color[ 1 ], color[ 2 ], 255 )
	}
}

// The member's own callsign card. Until we know it (an older PartyUp, or the main menu, where the
// game hasn't loaded its cards yet), just their name.
void function PartyUp_HubDrawCard( HubSlot slot, string name, string card )
{
	if ( CallingCards_GetCount() == 0 || !IsFullyConnected() )
		card = ""
	string key = name + "\n" + card
	if ( key == slot.shownCard )
		return
	slot.shownCard = key

	Hud_SetVisible( slot.card, card != "" )
	Hud_SetVisible( slot.name, card == "" )
	Hud_SetText( slot.name, PartyUp_Cut( name, 24 ) )
	if ( card == "" )
		return

	array<string> parts = split( card, "." )
	int gen = maxint( PartyUp_ParseInt( parts[ 2 ], 1 ), 1 )
	int level_ = maxint( PartyUp_ParseInt( parts[ 3 ], 1 ), 1 )
	CallingCard banner = CallingCard_GetByIndex( PartyUp_ParseInt( parts[ 0 ], 0 ) )
	CallsignIcon patch = CallsignIcon_GetByIndex( PartyUp_ParseInt( parts[ 1 ], 0 ) )
	var rui = Hud_GetRui( slot.card )
	RuiSetImage( rui, "cardImage", banner.image )
	RuiSetInt( rui, "layoutType", banner.layoutType )
	RuiSetImage( rui, "iconImage", patch.image )
	RuiSetImage( rui, "cardGenImage", GetGenIcon( gen, level_ ) )
	RuiSetString( rui, "playerLevel", PlayerXPDisplayGenAndLevel( gen, level_ ) )
	RuiSetString( rui, "playerName", name )
}

// The line under a card, and its color: green and red only while the party gets ready.
string function PartyUp_HubState( table st, int index, array<int> color )
{
	bool leads = index == PartyUp_LeaderIndex( st )
	if ( PartyUp_ListFlag( st, "talking", index ) )
	{
		color[ 0 ] = 255; color[ 1 ] = 255; color[ 2 ] = 255
		return Localize( "#PU_TALKING" )
	}
	string needs = PartyUp_ListText( st, "needsList", index )
	if ( needs != "" )
	{
		color[ 0 ] = 254; color[ 1 ] = 184; color[ 2 ] = 0
		return needs == "+" ? Localize( "#PU_HUB_GETTING_MODS" ) : Localize( "#PU_HUB_MISSING_MODS" )
	}
	if ( PartyUp_ListFlag( st, "waitList", index ) )
		return Localize( "#PU_HUB_WAITING_FOR_A_SLOT" )
	if ( PartyUp_ListFlag( st, "afkList", index ) )
		return Localize( "#PU_HUB_AFK" )
	array pings = expect array( st.pings )
	if ( index < pings.len() && pings[ index ] >= 0 )
		return leads ? Localize( "#PU_HUB_PARTY_LEADER_MS", pings[ index ] ) : Localize( "#PU_HUB_MS", pings[ index ] )
	if ( leads )
	{
		color[ 0 ] = 254; color[ 1 ] = 184; color[ 2 ] = 0
		return Localize( "#PU_HUB_PARTY_LEADER" )
	}
	if ( st.server != "" )
		return Localize( "#PU_HUB_IN_THE_PARTY" )
	if ( PartyUp_ListFlag( st, "readyList", index ) )
	{
		color[ 0 ] = 90; color[ 1 ] = 220; color[ 2 ] = 110
		return Localize( "#PU_HUB_READY" )
	}
	color[ 0 ] = 255; color[ 1 ] = 112; color[ 2 ] = 104
	return Localize( "#PU_HUB_NOT_READY" )
}

string function PartyUp_InviteText( table st )
{
	if ( GetConVarBool( "party_streamer" ) )
		return Localize( "#PU_HUB_A_FRIEND_INVITED_YOU_TO" )
	return Localize( "#PU_HUB_INVITED_YOU_TO_THEIR_PARTY", expect string( st.invite ) )
}

// ---------------------------------------------------------------- what's going on

array<string> function PartyUp_HubInfo( table st )
{
	array<string> info
	if ( !st.steam )
	{
		info.append( st.error == "" ? Localize( "#PU_STEAM_ISNT_CONNECTED_YET" ) : Localize( expect string( st.error ) ) )
	}
	else if ( file.mode == "member" )
	{
		int index = PartyUp_HubPicked( st )
		info.append( PartyUp_ShownMember( st, index ) )
		string song = PartyUp_ListText( st, "songs", index )
		if ( song != "" )
			info.append( Localize( "#PU_HUB_LISTENING_TO", song ) )
	}
	else if ( !st.inParty )
	{
		info.append( st.invite != "" ? PartyUp_InviteText( st ) : Localize( "#PU_HUB_PLAY_TOGETHER_INVITE_FRIENDS_AND" ) )
		info.append( Localize( "#PU_HUB_THE_PARTY_LEADER_PICKS_THE" ) )
	}
	else
	{
		string server = PartyUp_ShownServer( expect string( st.server ) )
		int[2] ready = PartyUp_ReadyCount( st )
		string who = GetConVarBool( "party_streamer" ) ? Localize( "#PU_HUB_THE_LEADER" ) : expect string( st.leaderName )
		if ( st.hostMode != "" || st.hostKind != "" )
			info.append( st.leader ? Localize( "#PU_HUB_YOURE_HOSTING_A_PRIVATE_MATCH" ) : Localize( "#PU_HUB_IS_HOSTING_A_PRIVATE_MATCH", who ) )
		else if ( st.leader == true && PartyUp_InOwnMatch() )
			info.append( IsSingleplayer() ? Localize( "#PU_HUB_YOURE_IN_THE_CAMPAIGN" ) : Localize( "#PU_HUB_YOURE_IN_A_PRIVATE_MATCH" ) )
		else if ( st.leader )
			info.append( server == "" ? Localize( "#PU_HUB_YOURE_IN_THE_LOBBY" ) : Localize( "#PU_HUB_YOURE_ON", server ) )
		else
			info.append( server == "" ? Localize( "#PU_HUB_IS_IN_THE_LOBBY", who ) : Localize( "#PU_HUB_IS_ON", who, server ) )

		if ( server == "" && ready[ 1 ] > 0 )
		{
			if ( ready[ 0 ] == ready[ 1 ] )
				info.append( st.leader ? Localize( "#PU_HUB_EVERYONE_IS_READY_YOU_CAN" ) : Localize( "#PU_HUB_EVERYONE_IS_READY_WAITING_FOR" ) )
			else if ( st.leader )
				info.append( Localize( "#PU_HUB_OF_READY_YOU_CAN_START", ready[ 0 ], ready[ 1 ] ) )
			else
				info.append( st.meReady ? Localize( "#PU_HUB_OF_READY", ready[ 0 ], ready[ 1 ] ) : Localize( "#PU_HUB_OF_READY_READY_UP_SO", ready[ 0 ], ready[ 1 ] ) )
		}
		string status = PartyUp_JoinStatus()
		if ( status != "" )
			info.append( status )
		if ( !st.leader && !GetConVarBool( "party_follow" ) )
			info.append( Localize( "#PU_HUB_FOLLOW_LEADER_IS_OFF_SO" ) )
		string jam = PartyUp_HubJamInfo( st )
		if ( jam != "" )
			info.append( jam )
		if ( st.voiceError != "" && GetConVarInt( "party_voice" ) != 0 )
			info.append( Localize( "#PU_VOICE_CHAT", st.voiceError ) )
	}
	string update = PartyUp_UpdateNotice()
	if ( update != "" )
		info.append( update )
	if ( file.lastNotice != "" && info.len() < maxint( file.infoLines.len(), INFO_LARGE ) && !info.contains( file.lastNotice ) )
		info.append( file.lastNotice )
	return info
}

// ---------------------------------------------------------------- focus and clicks

void function PartyUp_HubActionFocused( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	PartyUp_HubHelp( index < file.actions.len() ? file.actions[ index ].help : "" )
}

void function PartyUp_HubHelp( string text )
{
	if ( text == file.shownHelp )
		return
	file.shownHelp = text
	Hud_SetText( file.description, text )
}

void function PartyUp_HubSlotFocused( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	Hud_Show( file.slots[ index ].focus )
	table st = PartyUp_GetStatus()
	array members = expect array( st.members )
	table ornull guest = PartyUp_HubGuestAt( st, index )
	if ( guest != null )
	{
		expect table( guest )
		string text = Localize( "#PU_HUB_PLAYS_ON_THE_SAME_SCREEN", PartyUp_ShownGuest( st, guest ), PartyUp_ShownMember( st, expect int( guest.member ) ) )
		PartyUp_HubHelp( text + ( PartyUp_HubMayRemove( st, guest ) ? "\n\n" + Localize( "#PU_HUB_PICK_TO_REMOVE" ) : "" ) )
	}
	else if ( index >= members.len() )
		PartyUp_HubHelp( Localize( "#PU_HUB_INVITE_A_FRIEND_TO_THIS" ) )
	else
	{
		string song = PartyUp_ListText( st, "songs", index )
		string needs = PartyUp_ListText( st, "needsList", index )
		PartyUp_HubHelp( ( index == PartyUp_MyIndex( st ) ? Localize( "#PU_HUB_THATS_YOU" ) : Localize( "#PU_HUB_PICK_FOR_MORE", PartyUp_ShownMember( st, index ) ) )
			+ ( needs == "" ? "" : ( needs == "+" ? "\n\n" + Localize( "#PU_HUB_GETTING_MODS_FOR_THE_LEADERS" ) : "\n\n" + Localize( "#PU_HUB_CANT_JOIN_THE_LEADERS_MATCH", needs ) ) )
			+ ( song != "" ? "\n\n" + Localize( "#PU_HUB_LISTENING_TO", song ) : "" ) )
	}
}

// The leader can, and so can whoever's couch it is.
bool function PartyUp_HubMayRemove( table st, table guest )
{
	return st.leader == true || guest.member == PartyUp_MyIndex( st )
}

void function PartyUp_HubSlotUnfocused( var button )
{
	Hud_Hide( file.slots[ int( Hud_GetScriptID( button ) ) ].focus )
}

void function PartyUp_HubSlotClicked( var button )
{
	table st = PartyUp_GetStatus()
	array members = expect array( st.members )
	int index = int( Hud_GetScriptID( button ) )
	if ( !st.steam )
		return
	table ornull guest = PartyUp_HubGuestAt( st, index )
	if ( guest != null )
	{
		expect table( guest )
		if ( !PartyUp_HubMayRemove( st, guest ) )
			return
		file.modeName = PartyUp_ShownGuest( st, guest )
		file.modeId = PartyUp_HubGuestId( st, guest )
		PartyUp_HubSetMode( "guest" )
		return
	}
	if ( index >= members.len() )
	{
		PartyUp_OpenInvitePage( null )
		return
	}
	if ( index == PartyUp_MyIndex( st ) )
		return
	file.modeName = expect string( members[ index ] )
	file.modeId = PartyUp_ListText( st, "ids", index )
	PartyUp_HubSetMode( "member" )
}

void function PartyUp_HubActionClicked( var button )
{
	int index = int( Hud_GetScriptID( button ) )
	if ( index >= file.actions.len() )
		return
	string id = file.actions[ index ].id
	table st = PartyUp_GetStatus()

	// The list just changed under the mouse (a new row, or the page behind the last click): this
	// click was meant for what was here before.
	float left = file.movedUntil - Time()
	if ( left > 0.0 && left < 1.0 && !( index < file.before.len() && file.before[ index ] == id ) )
		return

	if ( file.actions[ index ].locked )
	{
		// Greyed out until everyone is ready: say who isn't.
		if ( id == "back" || ( id == "host" && PartyUp_HostsAgain() ) )
			PartyUp_ShowNotReadyList( PartyUp_RejoinNotReady(), true )
		else if ( PartyUp_WaitingForReady() )
			PartyUp_ShowNotReady()
		return
	}
	if ( id.find( "person " ) == 0 )
	{
		array people = expect array( st.people )
		int at = id.slice( 7 ).tointeger()
		if ( at >= people.len() )
			return
		table who = expect table( people[ at ] )
		file.modeId = expect string( who.id )
		file.modeName = expect string( who.name )
		PartyUp_HubSetMode( "person" )
		return
	}

	switch ( id )
	{
		case "none":
			return

		case "goback":
			PartyUp_HubBack()
			return

		case "people":
			file.peoplePage = 0
			PartyUp_HubSetMode( "people" )
			return

		case "tools":
			PartyUp_HubSetMode( "tools" )
			return

		case "page":
			file.peoplePage++
			break

		case "more":
			file.actionPage++
			break

		case "hoststop":
			PartyUp_HubAskStop( st )
			return

		case "leave":
			PartyUp_HubAskLeave( st )
			return

		case "inviteone":
			PU_InviteUser( file.modeId )
			PartyUp_HubSetMode( "people" )
			return

		case "jam":
			PartyUp_HubOpenJam( PartyUp_ListText( st, "jams", PartyUp_HubPicked( st ) ) )
			break

		case "joinjam":
			PartyUp_HubOpenJam( PartyUp_ListText( st, "jams", maxint( PartyUp_HubJamSharer( st ), 0 ) ) )
			break

		case "sharejam":
			PartyUp_HubShareJam()
			break

		case "stopjam":
			PU_Command( "JAM", "" )
			break

		case "letin":
			PU_Command( "LETIN" )
			break

		case "help":
			PartyUp_HubDialog( Localize( "#PU_HUB_CHAT_COMMANDS_2" ), PartyUp_HelpLines() )
			return

		case "diag":
			foreach ( line in PartyUp_DiagLines() )
				printt( "[Party] " + line )
			PartyUp_HubDialog( Localize( "#PU_HUB_DIAGNOSTICS_2" ), PartyUp_DiagLines() )
			return

		case "manager":
			PartyUp_OpenManager()
			return

		case "netcheck":
			file.netRunsBefore = st.netRuns
			file.netPending = true
			PU_Command( "NETCHECK" )
			break

		case "kickguest":
			table ornull guest = PartyUp_HubGuest( st )
			if ( guest != null )
			{
				expect table( guest )
				if ( guest.member == PartyUp_MyIndex( st ) )
					PU_Split( "remove " + guest.player )
				else
					PU_Command( "KICK", "#" + file.modeId )
			}
			PartyUp_HubSetMode( "main" )
			return

		case "lead":
		case "kick":
		case "mute":
		case "unmute":
		case "block":
		case "unblock":
		case "fav":
		case "unfav":
			// By Steam ID: it works for anyone, friend or not, and two people can have the same name.
			PU_Command( id.toupper(), file.modeId != "" ? "#" + file.modeId : file.modeName )
			break

		default:
			PartyUp_ButtonCommand( id )
	}
	PartyUp_HubRender()
}

void function PartyUp_HubAskStop( table st )
{
	if ( expect array( st.members ).len() < 2 || !PartyUp_InRemoteGame() )
	{
		PartyUp_HubStopHosting()
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_HUB_STOP_HOSTING_2" )
	dialogData.message = Localize( "#PU_HUB_YOUR_PARTY_DROPS_OUT_OF" )
	AddDialogButton( dialogData, Localize( "#PU_HUB_STOP_HOSTING" ), PartyUp_HubStopHosting )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

void function PartyUp_HubStopHosting()
{
	PartyUp_ButtonCommand( "host stop" )
}

void function PartyUp_HubAskLeave( table st )
{
	if ( expect array( st.members ).len() < 2 )
	{
		PU_Leave()
		return
	}
	DialogData dialogData
	dialogData.header = Localize( "#PU_HUB_LEAVE_THE_PARTY" )
	dialogData.message = st.leader ? Localize( "#PU_HUB_SOMEONE_ELSE_BECOMES_THE_PARTY" ) : Localize( "#PU_HUB_YOU_STAY_WHERE_YOU_ARE" )
	AddDialogButton( dialogData, Localize( "#PU_HUB_LEAVE_PARTY" ), PU_Leave )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

void function PartyUp_HubDialog( string header, array<string> lines )
{
	DialogData dialogData
	dialogData.header = header
	dialogData.message = PartyUp_JoinList( lines, "\n" )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// ---------------------------------------------------------------- lookups

// The member whose card was clicked, or -1 once they've left.
int function PartyUp_HubPicked( table st )
{
	return PartyUp_MemberIndex( st, file.modeId, file.modeName )
}

bool function PartyUp_HubListHas( table st, string key, string name )
{
	foreach ( item in expect array( st[ key ] ) )
	{
		if ( item == name )
			return true
	}
	return false
}

// The Recent Players entry for a Steam ID, or null.
table ornull function PartyUp_HubPerson( table st, string id )
{
	foreach ( item in expect array( st.people ) )
	{
		table who = expect table( item )
		if ( who.id == id )
			return who
	}
	return null
}
