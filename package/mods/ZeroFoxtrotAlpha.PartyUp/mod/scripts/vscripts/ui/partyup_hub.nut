untyped
// The Party page: what you can do on the left, the party as callsign cards on the right. An empty
// place invites a friend; a member's card opens what you can do with them.

global function PartyUp_AddHubMenu
global function PartyUp_HubNotice

const int HUB_ACTIONS = 13
const int HUB_SLOTS = 8
const int HUB_INFO = 6
const int PEOPLE_PER_PAGE = 9
const float HUB_REFRESH = 0.5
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
	// The rows as they were before the last change, and how long clicks still count for those.
	array<string> before
	float movedUntil = 0.0
	string drawnMode = ""
	// "main", or a list you got to from there: "member", "people", "person" or "tools".
	string mode = "main"
	string modeId = ""   // person: their Steam ID
	string modeName = "" // member and person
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
	AddMenu( "PartyUpHubMenu", $"resource/ui/menus/partyup_hub.menu", PartyUp_InitHubMenu )
}

void function PartyUp_InitHubMenu()
{
	RegisterSignal( "PartyUpHubClosed" )
	file.menu = GetMenu( "PartyUpHubMenu" )
	file.title = Hud_GetChild( file.menu, "Title" )
	file.description = Hud_GetChild( file.menu, "Description" )
	file.partyLabel = Hud_GetChild( file.menu, "LblParty" )

	for ( int i = 0; i < HUB_ACTIONS; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnAction" + i )
		file.actionButtons.append( button )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_HubActionClicked )
		AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_HubActionFocused )
	}
	for ( int i = 0; i < HUB_INFO; i++ )
		file.infoLines.append( Hud_GetChild( file.menu, "LblInfo" + i ) )
	for ( int i = 0; i < HUB_SLOTS; i++ )
	{
		HubSlot slot
		slot.card = Hud_GetChild( file.menu, "SlotCard" + i )
		slot.name = Hud_GetChild( file.menu, "SlotName" + i )
		slot.state = Hud_GetChild( file.menu, "SlotState" + i )
		slot.focus = Hud_GetChild( file.menu, "SlotFocus" + i )
		file.slots.append( slot )
		var button = Hud_GetChild( file.menu, "BtnSlot" + i )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_HubSlotClicked )
		AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_HubSlotFocused )
		AddButtonEventHandler( button, UIE_LOSE_FOCUS, PartyUp_HubSlotUnfocused )
	}

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_HubOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_HubClosed )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_NAVIGATE_BACK, PartyUp_HubBack )
	AddMenuFooterOption( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	AddMenuFooterOption( file.menu, BUTTON_Y, "%[Y_BUTTON|]% Invite Friends", "Invite Friends", PartyUp_OpenInvitePage )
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
		PartyUp_HubDialog( "NETWORK CHECK", lines )
	}

	if ( file.jamPending && PartyUp_ListText( st, "jams", PartyUp_HubMyIndex( st ) ) != "" )
		file.jamPending = false
	else if ( file.jamPending && st.jamMisses != file.jamMissesBefore )
	{
		file.jamPending = false
		PartyUp_HubJamHelp()
	}

	// Lists that went away: the member left, or Steam did.
	if ( file.mode == "member" && PartyUp_HubMemberIndex( st, file.modeName ) == -1 )
		file.mode = "main"
	if ( file.mode == "person" && PartyUp_HubPerson( st, file.modeId ) == null )
		file.mode = "people"
	if ( !st.steam && file.mode != "tools" )
		file.mode = "main"

	PartyUp_HubDrawActions( st )
	PartyUp_HubDrawParty( st )

	array<string> info = PartyUp_HubInfo( st )
	foreach ( i, line in file.infoLines )
		Hud_SetText( line, i < info.len() ? info[ i ] : "" )
}

void function PartyUp_HubDrawActions( table st )
{
	bool streamer = GetConVarBool( "party_streamer" )
	string title = "Party"
	if ( file.mode == "people" )
		title = "Recent Players"
	else if ( file.mode == "tools" )
		title = "Help and Tools"
	else if ( file.mode != "main" )
		title = streamer ? "Pilot" : file.modeName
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

	foreach ( i, button in file.actionButtons )
	{
		bool used = i < file.actions.len()
		Hud_SetVisible( button, used )
		Hud_SetEnabled( button, used )
		if ( used )
		{
			Hud_SetText( button, file.actions[ i ].label )
			Hud_SetLocked( button, file.actions[ i ].locked )
		}
	}
	PartyUp_HubKeepPlace( before, focused, focusedId )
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
	bool inMatch = IsConnected() && !IsLobby()
	bool streamer = GetConVarBool( "party_streamer" )
	if ( !st.steam )
	{
		PartyUp_HubAdd( "none", "Connecting to Steam...", "Parties run over Steam. Start Titanfall 2 from Steam with Steam open, and this page comes alive.", true )
	}
	else if ( !st.inParty )
	{
		if ( st.invite != "" )
			PartyUp_HubAdd( "accept", streamer ? "Join Your Friend's Party" : "Join " + st.invite + "'s Party", "Accept the invite and join them." )
		PartyUp_HubAdd( "invite", "Invite Friends", "Pick from your Steam friends. A party starts with the first invite." )
		PartyUp_HubAdd( "create", "Create Party", "Start a party of your own. Friends can join you from Steam." )
		PartyUp_HubAdd( "rejoin", "Rejoin Last Party", "Go back to the party you were in last, if it's still going." )
		PartyUp_HubAdd( "find", "Find a Server", "Joins the busiest server with an open slot and no password." )
	}
	else
	{
		if ( st.discordAsk != "" )
			PartyUp_HubAdd( "letin", streamer ? "Let Someone In" : "Let " + st.discordAsk + " In", "They asked to join from Discord. This lets them." )
		bool waiting = PartyUp_WaitingForReady()
		string notReady = waiting ? "\n\nYou can start once everyone in the party is ready." : ""
		if ( st.leader )
		{
			string again = PartyUp_LeaderRejoinLabel( st )
			bool newcomers = again != "" && PartyUp_RejoinNotReady().len() > 0
			if ( again != "" )
				PartyUp_HubAdd( "back", again, "Back to the match you just left. Your party comes with you."
					+ ( newcomers ? "\n\nWhoever joined the party since then has to ready up first." : "" ), newcomers )
			bool own = PartyUp_InOwnMatch() && !IsSingleplayer()
			if ( st.hostMode == "" && ( !inMatch || own ) )
			{
				bool hostWaiting = PartyUp_HostNotReady().len() > 0
				PartyUp_HubAdd( "host", "Host Private Match", ( own ? "Opens the private match you're in to your party. Everyone joins by themselves with their own loadouts."
					: "A private match for your party, on your own PC. Everyone joins by themselves with their own loadouts. No port forwarding needed." )
					+ ( hostWaiting ? "\n\nYou can start once everyone in the party is ready." : "" ), hostWaiting )
			}
			if ( !inMatch )
			{
				PartyUp_HubAdd( "find", "Find a Server", "Joins the busiest server with room for the whole party." + notReady, waiting )
				PartyUp_HubAdd( "servers", "Browse Servers", "Every server with room for the whole party. Pick one and the party follows you in." + notReady, waiting )
			}
		}
		else
		{
			if ( PartyUp_SyncOffered() != "" && PartyUp_CanRejoinLeader( st ) )
				PartyUp_HubAdd( "sync", "Sync and Join", "Gets the mods the leader's match uses, turns them on and takes you there. You stay in the party.\n\n" + PartyUp_SyncOffered() )
			else if ( PartyUp_CanRejoinLeader( st ) )
				PartyUp_HubAdd( "back", "Rejoin the Leader's Match", "Go to the match your party leader is in." )
			// In the leader's private lobby there's nothing left to be ready for.
			bool there = !inMatch && PartyUp_LeaderHosts( st ) && PartyUp_InRemoteGame()
			if ( st.meReady && !there )
				PartyUp_HubAdd( "unready", "Not Ready", "Take back your ready. The leader has to wait until you're ready again." )
			else if ( inMatch )
				PartyUp_HubAdd( "ready", "Ready Up for the Next Match", "The leader can take the party on once everyone is ready, and you follow automatically." )
			else if ( !there )
				PartyUp_HubAdd( "ready", "Ready Up", "Tell the leader you're good to go. They can start once everyone is ready, and you follow them in automatically." )
		}
		if ( inMatch )
			PartyUp_HubAdd( "wheel", "Quick Chat", "Send the party a quick line, or type your own. You can put this on a key in Key Bindings." )
		else if ( IsLobby() && GetMenuVarBool( "isPrivateMatch" ) )
			PartyUp_HubAdd( "switch", "Switch Teams", "Move to the other team in this private match." )
		PartyUp_HubAdd( "invite", "Invite Friends", "Pick from your Steam friends." )
		PartyUp_HubJamAction( st )
	}
	if ( st.steam )
		PartyUp_HubAdd( "people", "Recent Players", "People you've partied with. Invite them again, or favorite, mute and block." )
	PartyUp_HubAdd( "voice", "Voice Chat: " + PartyUp_VoiceMode(), "Your microphone and output, how loud everyone is, and when the party hears you." )
	PartyUp_HubAdd( "settings", "Party Settings", "Following, the in-match party display, privacy and more." )
	PartyUp_HubAdd( "tools", "Help and Tools", "Key bindings, chat commands, and what to check when something isn't working." )
	if ( st.inParty == true && st.leader == true && st.hostMode != "" )
		PartyUp_HubAdd( "hoststop", "Stop Hosting", "Ends your private match for the party. You stay in it." )
	if ( st.inParty )
		PartyUp_HubAdd( "leave", "Leave Party", st.leader ? "Leave the party. Someone else becomes the leader." : "Leave the party. You stay where you are." )
}

// Share your own Jam, stop sharing it, or join the one somebody else is sharing.
void function PartyUp_HubJamAction( table st )
{
	int me = PartyUp_HubMyIndex( st )
	if ( PartyUp_ListText( st, "jams", me ) != "" )
	{
		PartyUp_HubAdd( "stopjam", "Stop Sharing Jam", "Takes the Join button away from the party. Your Jam keeps going in Spotify." )
		return
	}
	int sharer = PartyUp_HubJamSharer( st )
	if ( sharer == -1 )
		PartyUp_HubAdd( "sharejam", "Share Spotify Jam", "Listen to music together. Copy your Jam's invite link in Spotify, then click this, and the party gets a Join button." )
	else
		PartyUp_HubAdd( "joinjam", "Join " + PartyUp_ShownMember( st, sharer ) + "'s Jam", "Opens their Spotify Jam, so you hear the same music." )
}

string function PartyUp_HubJamInfo( table st )
{
	if ( PartyUp_ListText( st, "jams", PartyUp_HubMyIndex( st ) ) != "" )
	{
		return expect array( st.members ).len() == 1 ? "You're sharing your Spotify Jam. Whoever joins the party gets a Join button."
			: "You're sharing your Spotify Jam. The others have a Join button on this page."
	}
	int sharer = PartyUp_HubJamSharer( st )
	return sharer == -1 ? "" : PartyUp_ShownMember( st, sharer ) + " is sharing a Spotify Jam. Join it from the list on the left."
}

int function PartyUp_HubMyIndex( table st )
{
	return PartyUp_HubMemberIndex( st, expect string( st.me ) )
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
	dialogData.header = "COPY YOUR JAM LINK FIRST"
	dialogData.message = "1. In Spotify, start a Jam.\n2. Open its invite options and copy the link.\n3. Come back here and choose Try Again."
	AddDialogButton( dialogData, "Try Again", PartyUp_HubShareJam )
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
	int index = PartyUp_HubMemberIndex( st, file.modeName )
	PartyUp_HubAdd( "goback", "Back", "Back to the party." )
	if ( st.leader )
	{
		PartyUp_HubAdd( "lead", "Make Party Leader", "They pick the matches from now on, and you follow." )
		PartyUp_HubAdd( "kick", "Remove from Party", "They can be invited again." )
	}
	if ( PartyUp_ListText( st, "jams", index ) != "" )
		PartyUp_HubAdd( "jam", "Join Spotify Jam", "Opens their Spotify Jam link in your browser." )
	PartyUp_HubListActions( PartyUp_HubListHas( st, "favoriteNames", file.modeName ), PartyUp_HubListHas( st, "mutedNames", file.modeName ), false )
}

void function PartyUp_HubPeopleActions( table st, bool streamer )
{
	array people = expect array( st.people )
	int pages = maxint( ( people.len() + PEOPLE_PER_PAGE - 1 ) / PEOPLE_PER_PAGE, 1 )
	file.peoplePage = file.peoplePage % pages
	PartyUp_HubAdd( "goback", "Back", "Back to the Party page." )
	PartyUp_HubAdd( "inviterecent", "Invite Your Last Party", "Invites everyone from the last party you were in.", people.len() == 0 )
	int first = file.peoplePage * PEOPLE_PER_PAGE
	for ( int i = first; i < people.len() && i < first + PEOPLE_PER_PAGE; i++ )
	{
		table who = expect table( people[ i ] )
		string name = streamer ? "Pilot " + ( i + 1 ) : expect string( who.name )
		string tag = who.blocked ? "  [Blocked]" : ( who.muted ? "  [Muted]" : ( who.fav ? "  [Favorite]" : "" ) )
		PartyUp_HubAdd( "person " + i, name + tag, "Invite " + ( streamer ? "them" : name ) + ", or favorite, mute or block." )
	}
	if ( pages > 1 )
		PartyUp_HubAdd( "page", "More Players  (" + ( file.peoplePage + 1 ) + "/" + pages + ")", "Shows the next players." )
}

void function PartyUp_HubPersonActions( table st )
{
	table who = expect table( PartyUp_HubPerson( st, file.modeId ) )
	PartyUp_HubAdd( "goback", "Back", "Back to Recent Players." )
	if ( who.member )
		PartyUp_HubAdd( "none", "In Your Party", "They're already here.", true )
	else if ( !who.blocked )
		PartyUp_HubAdd( "inviteone", "Invite to Party", "They get the invite in Steam, and in the game if they're in the lobby." )
	PartyUp_HubListActions( expect bool( who.fav ), expect bool( who.muted ), expect bool( who.blocked ) )
}

void function PartyUp_HubListActions( bool fav, bool muted, bool blocked )
{
	PartyUp_HubAdd( fav ? "unfav" : "fav", fav ? "Remove from Favorites" : "Add to Favorites", "Favorites can invite you while Do Not Disturb is set to Favorites Only." )
	PartyUp_HubAdd( muted ? "unmute" : "mute", muted ? "Unmute" : "Mute", "You won't see their party chat, hear them, or see their pings." )
	PartyUp_HubAdd( blocked ? "unblock" : "block", blocked ? "Unblock" : "Block", "No invites, party chat or voice from them." )
}

void function PartyUp_HubToolActions( table st )
{
	PartyUp_HubAdd( "goback", "Back", "Back to the Party page." )
	PartyUp_HubAdd( "keys", "Key Bindings", "Push to talk, quick chat, ping, ready up and this page can each have a key. They're under PartyUp at the bottom of the list." )
	PartyUp_HubAdd( "help", "Chat Commands", "Everything here also works from chat, with /p." )
	PartyUp_HubAdd( "netcheck", file.netPending ? "Checking..." : "Network Check", "Checks that your PC can host a private match for the party. It's the same check as Network in the PartyUp Manager.", file.netPending || !st.steam )
	PartyUp_HubAdd( "update", "Check for Updates", "Looks for a newer PartyUp." )
	PartyUp_HubAdd( "manager", PartyUp_UpdateNotice() == "" ? "PartyUp Manager" : "Update in PartyUp Manager", "Opens the PartyUp Manager on your desktop: updates, mods, servers and your setup. The game keeps running." )
	PartyUp_HubAdd( "diag", "Diagnostics", "What PartyUp sees right now, for bug reports. It's also written to your Northstar log." )
}

// ---------------------------------------------------------------- the cards

void function PartyUp_HubDrawParty( table st )
{
	array members = expect array( st.members )
	string name = expect string( st.partyName )
	Hud_SetText( file.partyLabel, st.inParty ? ( name != "" ? name : "Your Party" ) + "   " + members.len() + "/8" : "Your Party" )

	foreach ( i, slot in file.slots )
	{
		bool here = st.inParty == true && i < members.len()
		PartyUp_HubDrawCard( slot, st, i, here )
		if ( !here )
		{
			Hud_SetText( slot.state, st.steam ? "+ Invite" : "" )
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
void function PartyUp_HubDrawCard( HubSlot slot, table st, int index, bool here )
{
	string name = here ? PartyUp_ShownMember( st, index ) : ""
	string card = here && CallingCards_GetCount() > 0 && IsFullyConnected() ? PartyUp_ListText( st, "cards", index ) : ""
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
	array members = expect array( st.members )
	bool leads = members[ index ] == st.leaderName
	if ( PartyUp_ListFlag( st, "talking", index ) )
	{
		color[ 0 ] = 255; color[ 1 ] = 255; color[ 2 ] = 255
		return "Talking"
	}
	string needs = PartyUp_ListText( st, "needsList", index )
	if ( needs != "" )
	{
		color[ 0 ] = 254; color[ 1 ] = 184; color[ 2 ] = 0
		return needs == "+" ? "Getting Mods" : "Missing Mods"
	}
	if ( PartyUp_ListFlag( st, "waitList", index ) )
		return "Waiting for a Slot"
	if ( PartyUp_ListFlag( st, "afkList", index ) )
		return "AFK"
	array pings = expect array( st.pings )
	if ( index < pings.len() && pings[ index ] >= 0 )
		return ( leads ? "Party Leader  " : "" ) + pings[ index ] + " ms"
	if ( leads )
	{
		color[ 0 ] = 254; color[ 1 ] = 184; color[ 2 ] = 0
		return "Party Leader"
	}
	if ( st.server != "" )
		return "In the Party"
	if ( PartyUp_ListFlag( st, "readyList", index ) )
	{
		color[ 0 ] = 90; color[ 1 ] = 220; color[ 2 ] = 110
		return "Ready"
	}
	color[ 0 ] = 255; color[ 1 ] = 112; color[ 2 ] = 104
	return "Not Ready"
}

// ---------------------------------------------------------------- what's going on

array<string> function PartyUp_HubInfo( table st )
{
	array<string> info
	if ( !st.steam )
	{
		info.append( st.error == "" ? "Steam isn't connected yet." : expect string( st.error ) )
	}
	else if ( file.mode == "member" )
	{
		int index = PartyUp_HubMemberIndex( st, file.modeName )
		info.append( PartyUp_ShownMember( st, index ) )
		string song = PartyUp_ListText( st, "songs", index )
		if ( song != "" )
			info.append( "Listening to " + song )
	}
	else if ( !st.inParty )
	{
		info.append( st.invite != "" ? ( GetConVarBool( "party_streamer" ) ? "A friend" : expect string( st.invite ) ) + " invited you to their party." : "Play together: invite friends and stay together from match to match." )
		info.append( "The party leader picks the match, and everyone follows automatically." )
	}
	else
	{
		string server = PartyUp_ShownServer( expect string( st.server ) )
		int[2] ready = PartyUp_ReadyCount( st )
		string who = st.leader ? "You're" : ( GetConVarBool( "party_streamer" ) ? "The leader is" : st.leaderName + " is" )
		if ( st.hostMode != "" || st.hostKind != "" )
			info.append( st.leader ? "You're hosting a private match for the party." : who + " hosting a private match for the party." )
		else if ( st.leader == true && PartyUp_InOwnMatch() )
			info.append( IsSingleplayer() ? "You're in the campaign." : "You're in a private match of your own. Host Private Match opens it to your party." )
		else
			info.append( server == "" ? who + " in the lobby." : who + " on " + server + "." )

		if ( server == "" && ready[ 1 ] > 0 )
		{
			if ( ready[ 0 ] == ready[ 1 ] )
				info.append( st.leader ? "Everyone is ready. You can start." : "Everyone is ready. Waiting for the leader to start." )
			else
				info.append( ready[ 0 ] + " of " + ready[ 1 ] + " ready." + ( st.leader ? " You can start once everyone is." : ( st.meReady ? "" : " Ready up so the leader can start." ) ) )
		}
		string status = PartyUp_JoinStatus()
		if ( status != "" )
			info.append( status )
		if ( !st.leader && !GetConVarBool( "party_follow" ) )
			info.append( "Follow Leader is off, so you'll stay where you are." )
		string jam = PartyUp_HubJamInfo( st )
		if ( jam != "" )
			info.append( jam )
		if ( st.voiceError != "" && GetConVarInt( "party_voice" ) != 0 )
			info.append( "Voice chat: " + st.voiceError + "." )
	}
	string update = PartyUp_UpdateNotice()
	if ( update != "" )
		info.append( update )
	if ( file.lastNotice != "" && info.len() < HUB_INFO && !info.contains( file.lastNotice ) )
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
	if ( index >= members.len() )
		PartyUp_HubHelp( "Invite a friend to this place." )
	else
	{
		string song = PartyUp_ListText( st, "songs", index )
		string needs = PartyUp_ListText( st, "needsList", index )
		PartyUp_HubHelp( ( members[ index ] == st.me ? "That's you." : "Click " + PartyUp_ShownMember( st, index ) + " for more." )
			+ ( needs == "" ? "" : ( needs == "+" ? "\n\nGetting mods for the leader's match, then joining." : "\n\nCan't join the leader's match yet. Missing: " + needs ) )
			+ ( song != "" ? "\n\nListening to " + song : "" ) )
	}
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
	if ( index >= members.len() )
	{
		PartyUp_OpenInvitePage( null )
		return
	}
	if ( members[ index ] == st.me )
		return
	file.modeName = expect string( members[ index ] )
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
			PartyUp_HubOpenJam( PartyUp_ListText( st, "jams", PartyUp_HubMemberIndex( st, file.modeName ) ) )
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
			PartyUp_HubDialog( "CHAT COMMANDS", PartyUp_HelpLines() )
			return

		case "diag":
			foreach ( line in PartyUp_DiagLines() )
				printt( "[Party] " + line )
			PartyUp_HubDialog( "DIAGNOSTICS", PartyUp_DiagLines() )
			return

		case "manager":
			PartyUp_OpenManager()
			return

		case "netcheck":
			file.netRunsBefore = st.netRuns
			file.netPending = true
			PU_Command( "NETCHECK" )
			break

		case "lead":
		case "kick":
		case "mute":
		case "unmute":
		case "block":
		case "unblock":
		case "fav":
		case "unfav":
			// Someone from Recent Players goes by Steam ID, so it works for anyone, friend or not.
			PU_Command( id.toupper(), file.mode == "person" ? "#" + file.modeId : file.modeName )
			break

		default:
			PartyUp_ChatCommand( id )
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
	dialogData.header = "STOP HOSTING?"
	dialogData.message = "Your party drops out of the private match. You stay in it."
	AddDialogButton( dialogData, "Stop Hosting", PartyUp_HubStopHosting )
	AddDialogButton( dialogData, "#CANCEL" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

void function PartyUp_HubStopHosting()
{
	PartyUp_ChatCommand( "host stop" )
}

void function PartyUp_HubAskLeave( table st )
{
	if ( expect array( st.members ).len() < 2 )
	{
		PU_Leave()
		return
	}
	DialogData dialogData
	dialogData.header = "LEAVE THE PARTY?"
	dialogData.message = st.leader ? "Someone else becomes the party leader." : "You stay where you are, and stop following the leader."
	AddDialogButton( dialogData, "Leave Party", PU_Leave )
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

int function PartyUp_HubMemberIndex( table st, string name )
{
	foreach ( i, m in expect array( st.members ) )
	{
		if ( m == name )
			return i
	}
	return -1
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
