untyped
// Party chat in the game's own chat boxes. "/p <message>" goes to the party instead of the server,
// and in the main lobby everything typed does, since that box went to Networks, which is gone.

global function PartyUp_ChatInit

void function PartyUp_ChatInit()
{
	AddCallback_OnPreSendMessage( PartyUp_OnPreSendMessage )
	thread PartyUp_ChatThink()
}

ClClient_PreMessageStruct function PartyUp_OnPreSendMessage( ClClient_PreMessageStruct message )
{
	string text = strip( message.message )
	bool toParty = !message.isIngame && text != "" // the main lobby's box
	if ( text == "/p" || text == "/party" )
		text = "help"
	else if ( text.find( "/p " ) == 0 )
		text = strip( text.slice( 3 ) )
	else if ( text.find( "/party " ) == 0 )
		text = strip( text.slice( 7 ) )
	else if ( !toParty )
		return message
	else if ( !PU_Say( text ) )
	{
		message.sendMessage = false
		PU_LocalNotice( Localize( "#PU_CHAT_YOURE_NOT_IN_A_PARTY" ) )
		return message
	}
	else
	{
		message.sendMessage = false
		return message
	}

	// Party commands never reach the game server.
	message.sendMessage = false
	if ( text == "" )
		text = "help"
	if ( PartyUp_IsCommand( text ) )
		RunUIScript( "PartyUp_ChatCommand", text )
	else if ( !PU_Say( text ) )
		PU_LocalNotice( Localize( "#PU_YOURE_NOT_IN_A_PARTY" ) )
	return message
}

void function PartyUp_ChatThink()
{
	for ( ;; )
	{
		wait 0.2
		string line = PU_PollChat()
		while ( line != "" )
		{
			PartyUp_ShowChatLine( line )
			line = PU_PollChat()
		}
	}
}

void function PartyUp_ShowChatLine( string line )
{
	table chat = DecodeJSON( line )
	if ( !( "msg" in chat ) )
		return
	// Compact Chat: notices stay on the Party page and in the console.
	if ( chat.system && GetConVarBool( "party_compact" ) )
		return

	bool colorblind = GetConVarBool( "party_colorblind" )
	string text
	if ( chat.system )
	{
		text = ( colorblind ? "\x1b[93m" : "\x1b[95m" ) + Localize( "#PU_CHAT_TAG" ) + " " + chat.msg
	}
	else
	{
		string name = expect string( chat.name )
		if ( GetConVarBool( "party_streamer" ) && !( "me" in chat && chat.me ) )
			name = Localize( "#PU_PILOT" )
		text = ( colorblind ? "\x1b[97m" : "\x1b[111m" ) + Localize( "#PU_CHAT_TAG" ) + " " + name + ": \x1b[0m" + chat.msg
	}

	// 0 is the main lobby's box; 1 is the match's, which private match lobbies and the loadout
	// screen use too. Only one of them is ever on screen.
	NSChatWriteLine( IsLobby() && GetCurrentPlaylistName() != "private_match" ? 0 : 1, text )
}
