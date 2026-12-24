untyped
// The lobby: the chat bar at the bottom lists the party the way it used to list a network's
// members, and party invites come up in the game's own invite pop-up.

global function PartyUp_LobbyInit
global function PartyUp_LobbyThink

const int PANEL_MEMBERS = 8
const float INVITE_SHOWN = 30.0
const float LABEL_REFRESH = 5.0 // the game resets the label now and then

struct ChatPanel
{
	var label
	var hint
	var hintAlone // the same, a line lower: under your own name
	array<var> members
}

struct
{
	array<ChatPanel> panels
	string label = ""
	float labelAt = -99.0
	array<string> shown // what each member line says now
	var invitesSeen = null
	bool inviteOpen = false
} file

void function PartyUp_LobbyInit()
{
	RegisterSignal( "PartyUpInvitePopupDone" )

	array<string> menus = [ "LobbyMenu", "SearchMenu", "CommunitiesMenu" ]
	foreach ( name in menus )
	{
		if ( !( name in uiGlobal.menus ) || !Hud_HasChild( GetMenu( name ), "ChatroomPanel" ) )
			continue
		var panel = Hud_GetChild( GetMenu( name ), "ChatroomPanel" )
		ChatPanel chat
		chat.label = Hud_GetChild( panel, "CommunityChatRoomMode" )
		// Our lines come from a layout patch. If it isn't there, the game's own list stays.
		if ( Hud_HasChild( panel, "PartyUpMember0" ) )
		{
			chat.hint = Hud_GetChild( panel, "PartyUpHint" )
			chat.hintAlone = Hud_GetChild( panel, "PartyUpHintAlone" )
			for ( int i = 0; i < PANEL_MEMBERS; i++ )
				chat.members.append( Hud_GetChild( panel, "PartyUpMember" + i ) )
			// The old member list is always empty now, and hides the chat when it's clicked.
			Hud_Hide( Hud_GetChild( panel, "ChatRoom" ) )
			Hud_SetEnabled( Hud_GetChild( panel, "ChatRoom" ), false )
		}
		file.panels.append( chat )
	}
	for ( int i = 0; i < PANEL_MEMBERS; i++ )
		file.shown.append( "\x01" )

	var popup = Hud_GetChild( GetMenu( "LobbyMenu" ), "OpenInvitePanel" )
	AddEventHandlerToButton( popup, "JoinOpenInviteButton", UIE_CLICK, PartyUp_InvitePopupJoin )
}

void function PartyUp_LobbyThink( table st )
{
	PartyUp_InviteThink( st )
	if ( !IsConnected() || !IsLobby() || GetMenuVarBool( "isPrivateMatch" ) )
	{
		file.label = ""
		return
	}

	array members = expect array( st.members )
	int count = members.len()
	string label = "PARTY `2| `1Not in a Party"
	if ( st.inParty )
	{
		string name = expect string( st.partyName )
		if ( name == "" )
			name = GetConVarBool( "party_streamer" ) && !st.leader ? "Party" : PartyUp_LeaderShown( st ) + "'s Party"
		label = "PARTY `2| `1" + name + "  (" + count + "/8)"
	}
	if ( label != file.label || Time() - file.labelAt > LABEL_REFRESH )
	{
		file.label = label
		file.labelAt = Time()
		foreach ( ChatPanel chat in file.panels )
			SetLabelRuiText( chat.label, label )
	}

	string hint = st.inParty ? "" : "Create a party or invite friends, and everyone shows up here."
	string hintAlone = st.inParty == true && count == 1 ? "It's just you so far. Invite friends to fill your party." : ""
	foreach ( ChatPanel chat in file.panels )
	{
		if ( chat.hint == null )
			continue
		Hud_SetText( chat.hint, hint )
		Hud_SetText( chat.hintAlone, hintAlone )
	}

	for ( int i = 0; i < PANEL_MEMBERS; i++ )
	{
		bool here = st.inParty == true && i < count
		string text = here ? PartyUp_MemberLine( st, i ) : ""
		bool talking = here && PartyUp_ListFlag( st, "talking", i )
		string key = text + ( talking ? "*" : "" )
		if ( key == file.shown[ i ] )
			continue
		file.shown[ i ] = key
		bool me = here && members[ i ] == st.me
		foreach ( ChatPanel chat in file.panels )
		{
			if ( i >= chat.members.len() )
				continue
			Hud_SetText( chat.members[ i ], text )
			// The game's colors for this list: gold for you, white for the rest, brighter while talking.
			if ( me )
				Hud_SetColor( chat.members[ i ], 254, 184, 0, talking ? 255 : 200 )
			else
				Hud_SetColor( chat.members[ i ], 240, 240, 240, talking ? 255 : 160 )
		}
	}
}

string function PartyUp_LeaderShown( table st )
{
	foreach ( i, m in expect array( st.members ) )
	{
		if ( m == st.leaderName )
			return PartyUp_ShownMember( st, i )
	}
	return expect string( st.leaderName )
}

string function PartyUp_MemberLine( table st, int index )
{
	string line = PartyUp_ShownMember( st, index )
	array members = expect array( st.members )
	if ( members[ index ] == st.leaderName )
		return line + "  [Leader]"
	if ( PartyUp_ListFlag( st, "waitList", index ) )
		return line + "  [Waiting for a Slot]"
	if ( PartyUp_ListFlag( st, "afkList", index ) )
		return line + "  [AFK]"
	if ( st.server != "" )
		return line
	return line + ( PartyUp_ListFlag( st, "readyList", index ) ? "  [Ready]" : "  [Not Ready]" )
}

// ---------------------------------------------------------------- party invites

void function PartyUp_InviteThink( table st )
{
	if ( st.inviteCount == file.invitesSeen )
		return
	bool first = file.invitesSeen == null
	file.invitesSeen = st.inviteCount
	if ( ( first && st.inviteCount == 0 ) || st.invite == "" || st.inParty )
		return
	thread PartyUp_InvitePopup()
}

// "<friend> invited you to their party": the game's pop-up from Networks, with its countdown, the
// patches of whoever is already in the party, and a Join button.
void function PartyUp_InvitePopup()
{
	Signal( uiGlobal.signalDummy, "PartyUpInvitePopupDone" )
	EndSignal( uiGlobal.signalDummy, "PartyUpInvitePopupDone" )
	OnThreadEnd( function() : ()
	{
		file.inviteOpen = false
		HideOpenInvite()
	} )

	wait 0.5 // the inviter's lobby tells us who's in it a moment after the invite
	file.inviteOpen = true
	if ( GetConVarBool( "party_sounds" ) )
		EmitUISound( "UI_Networks_Invitation_Accepted" )

	var button = Hud_GetChild( Hud_GetChild( GetMenu( "LobbyMenu" ), "OpenInvitePanel" ), "JoinOpenInviteButton" )
	float until = Time() + INVITE_SHOWN
	while ( Time() < until )
	{
		table st = PartyUp_GetStatus()
		if ( st.inParty || st.invite == "" )
			return
		if ( IsConnected() && IsLobby() && !IsOpenInviteVisible() )
		{
			OpenInvite popup
			popup.numSlots = PANEL_MEMBERS
			popup.timeLeft = until - Time()
			foreach ( patch in expect array( st.invitePatches ) )
			{
				PartyMember member
				member.callsignIdx = PartyUp_ParseInt( expect string( patch ), 0 )
				popup.members.append( member )
			}
			popup.numClaimedSlots = popup.members.len()
			popup.numFreeSlots = PANEL_MEMBERS - popup.numClaimedSlots
			string from = GetConVarBool( "party_streamer" ) ? "A friend" : expect string( st.invite )
			ShowOpenInvite()
			UpdateOpenInvites( popup, "^FFC83200" + from + "^FFFFFFFF invited you to their party", "", null, int( ceil( popup.timeLeft ) ) )
			SetNamedRuiText( button, "buttonText", "Join Party" )
			Hud_Show( button )
		}
		wait 0.1
	}
}

void function PartyUp_InvitePopupJoin( var button )
{
	if ( !file.inviteOpen )
		return
	EmitUISound( "UI_Networks_Invitation_Accepted" )
	PU_AcceptInvite()
	Signal( uiGlobal.signalDummy, "PartyUpInvitePopupDone" )
}
