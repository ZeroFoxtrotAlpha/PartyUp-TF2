untyped
// The lobby: the chat bar at the bottom lists the party the way it used to list a network's
// members, and party invites come up in the game's own invite pop-up.

global function PartyUp_LobbyInit
global function PartyUp_LobbyThink

const int PANEL_MEMBERS = 8
const float INVITE_SHOWN = 30.0
const float LABEL_REFRESH = 5.0 // the game resets the label now and then
const float TIP_AFTER = 1.5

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
	float tipAt = -1.0 // since when nothing is in the way of the first tip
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
	if ( !PartyUp_InMainLobby() )
	{
		file.label = ""
		return
	}

	PartyUp_FirstTip( st )

	int count = expect array( st.members ).len()
	array couches = expect array( st.couchList )
	string label = Localize( "#PU_LOBBY_PARTY_2_1NOT_IN_A" )
	if ( st.inParty )
	{
		string name = expect string( st.partyName )
		if ( name == "" )
			name = GetConVarBool( "party_streamer" ) && !st.leader ? Localize( "#PU_PARTY" ) : Localize( "#PU_LOBBY_S_PARTY", PartyUp_LeaderShown( st ) )
		label = Localize( "#PU_LOBBY_PARTY_2_1_8", name, st.peopleCount )
	}
	if ( label != file.label || Time() - file.labelAt > LABEL_REFRESH )
	{
		file.label = label
		file.labelAt = Time()
		foreach ( ChatPanel chat in file.panels )
			SetLabelRuiText( chat.label, label )
	}

	string hint = st.inParty ? "" : Localize( PU_Complete() ? "#PU_LOBBY_CREATE_A_PARTY_OR_INVITE" : "#PU_LOBBY_ISNT_COMPLETE" )
	string hintAlone = st.inParty == true && count == 1 ? Localize( "#PU_LOBBY_ITS_JUST_YOU_SO_FAR" ) : ""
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
		if ( !here && i - count < couches.len() ) // then whoever sits next to them
			text = PartyUp_ShownGuest( st, expect table( couches[ i - count ] ) )
		bool talking = here && PartyUp_ListFlag( st, "talking", i )
		string key = text + ( talking ? "*" : "" )
		if ( key == file.shown[ i ] )
			continue
		file.shown[ i ] = key
		bool me = here && i == PartyUp_MyIndex( st )
		foreach ( ChatPanel chat in file.panels )
		{
			if ( i >= chat.members.len() )
				continue
			Hud_SetText( chat.members[ i ], text )
			// The game's colors for this list: gold for you, white for the rest, brighter while talking.
			if ( me )
				Hud_SetColor( chat.members[ i ], 254, 184, 0, talking ? 255 : 220 )
			else
				Hud_SetColor( chat.members[ i ], 240, 240, 240, talking ? 255 : 210 )
		}
	}
}

string function PartyUp_LeaderShown( table st )
{
	int index = PartyUp_LeaderIndex( st )
	return index == -1 ? expect string( st.leaderName ) : PartyUp_ShownMember( st, index )
}

string function PartyUp_MemberLine( table st, int index )
{
	string line = PartyUp_ShownMember( st, index )
	if ( index == PartyUp_LeaderIndex( st ) )
		return Localize( "#PU_LOBBY_LEADER", line )
	if ( PartyUp_ListFlag( st, "waitList", index ) )
		return Localize( "#PU_LOBBY_WAITING_FOR_A_SLOT", line )
	if ( PartyUp_ListFlag( st, "afkList", index ) )
		return Localize( "#PU_LOBBY_AFK", line )
	if ( st.server != "" )
		return line
	return line + ( PartyUp_ListFlag( st, "readyList", index ) ? "  " + Localize( "#PU_LOBBY_READY" ) : "  " + Localize( "#PU_LOBBY_NOT_READY" ) )
}

// The first time in the game: how to play with a friend. Said once, and never to somebody who was in a
// party before.
void function PartyUp_FirstTip( table st )
{
	if ( GetConVarBool( "party_first_tip" ) )
		return
	if ( st.inParty || expect array( st.people ).len() > 0 )
	{
		SetConVarBool( "party_first_tip", true )
		return
	}
	bool free = st.steam == true && st.invite == "" && uiGlobal.activeMenu == GetMenu( "LobbyMenu" )
	if ( !free || file.tipAt < 0.0 || Time() < file.tipAt )
	{
		file.tipAt = free ? Time() : -1.0
		return
	}
	if ( Time() - file.tipAt < TIP_AFTER )
		return
	SetConVarBool( "party_first_tip", true )
	SavePlayerSettings()
	DialogData dialogData
	dialogData.header = Localize( "#PU_LOBBY_TIP" )
	dialogData.message = Localize( "#PU_LOBBY_TIP_TEXT" )
	AddDialogButton( dialogData, Localize( "#PU_INVITE_FRIENDS" ), PartyUp_FirstTipInvite )
	AddDialogButton( dialogData, Localize( "#PU_SYNC_NOT_NOW" ) )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

void function PartyUp_FirstTipInvite()
{
	PartyUp_OpenInvitePage( null )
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
			string text = GetConVarBool( "party_streamer" ) ? Localize( "#PU_LOBBY_FFC83200A_FRIEND_FFFFFFFF_INVITED_YOU" )
				: Localize( "#PU_LOBBY_FFC83200_FFFFFFFF_INVITED_YOU_TO", expect string( st.invite ) )
			ShowOpenInvite()
			UpdateOpenInvites( popup, text, "", null, int( ceil( popup.timeLeft ) ) )
			SetNamedRuiText( button, "buttonText", Localize( "#PU_LOBBY_JOIN_PARTY" ) )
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
