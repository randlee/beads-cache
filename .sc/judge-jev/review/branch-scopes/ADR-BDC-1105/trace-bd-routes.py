import json,subprocess,hashlib
from pathlib import Path
checkout=Path('/Users/randlee/github/beads');rev='ce62805ad0bad50d7dd811df43b2e604117c28d7';W=Path('.sc/judge-jev/review/branch-scopes/ADR-BDC-1105')
def source(p):return subprocess.check_output(['git','show',rev+':'+p],cwd=checkout,text=True)
ranges={
 'cmd/bd/label.go':[(64,73),(152,184),(1059,1080)],'cmd/bd/search.go':[(59,66),(89,105)],'cmd/bd/comments.go':[(103,126)],
 'cmd/bd/create.go':[(70,105)],'cmd/bd/create_proxied_server.go':[(249,271)],
 'internal/httpclient/lifecycle.go':[(358,367),(399,427),(482,519),(522,557),(1038,1059),(1230,1268)],
 'internal/httpclient/detail_reads.go':[(37,63),(66,84),(121,143)],
 'internal/httpclient/role_reader.go':[(18,28),(41,80),(82,138),(148,166)],
 'internal/httpclient/wire/handshake.go':[(28,121),(134,201),(228,235),(332,372),(392,402),(689,713)],
 'internal/httpclient/wire/paths.go':[(69,95),(124,156)],
 'internal/httpclient/wire/writes.go':[(45,55),(72,78),(93,103),(117,127),(140,151),(157,180),(286,304),(352,371),(393,430)],
 'internal/httpclient/readyclaimer.go':[(85,133)],'internal/httpclient/batchgetter.go':[(58,88)],
 'internal/httpclient/list_walk.go':[(200,219),(403,409)],'internal/httpclient/deleter.go':[(62,74),(115,132)],
 'internal/httpclient/batchcloser.go':[(453,472)],'internal/httpclient/heartbeater.go':[(67,88)],'internal/httpclient/dispatch.go':[(18,27),(41,52)]}
snippets=[]
for p,rr in ranges.items():
 body=source(p);lines=body.splitlines()
 for lo,hi in rr:snippets.append({'path':p,'first_line':lo,'last_line':min(hi,len(lines)),'file_sha256':hashlib.sha256(body.encode()).hexdigest(),'lines':[{'line':i,'text':lines[i-1]}for i in range(lo,min(hi,len(lines))+1)]})
commands=[
 ('create','POST /v0/beads/issues','issues.create','wire/writes.go72-78'),
 ('create --file','POST /v0/beads/issues:batchCreate','issues.batchCreate','cmd/bd/create.go77-90;create_proxied_server.go249-267;wire/writes.go407-408'),
 ('show','GET /v0/beads/issues/{id}; batchGet optional with get-one fallback','issues.get','role_reader.go148-166;batchgetter.go70-76'),
 ('list','GET /v0/beads/issues','issues.list','role_reader.go70-80;list_walk.go403-409'),
 ('search','GET /v0/beads/issues?q=...','issues.list + issues.list.search','cmd/bd/search.go59-66,94-98;role_reader.go96,121-135'),
 ('ready','GET /v0/beads/ready','ready.list','role_reader.go41-56'),
 ('ready --claim','POST /v0/beads/issues:claimNext','issues.claimNext','readyclaimer.go110-133;wire/writes.go140-149'),
 ('blocked','GET /v0/beads/blocked','blocked.list','blockedlister.go33-38;wire/handshake.go118'),
 ('update','PATCH /v0/beads/issues/{id}','issues.update','lifecycle.go427;wire/writes.go286-300'),
 ('update --claim','PATCH /v0/beads/issues/{id} when issues.update.claim; bare claim falls back POSTissue:claim otherwise','issues.update.claim conditional combined-shape; issues.claim fallback','lifecycle.go358-367,412-419,482-519'),
 ('unclaim','POST /v0/beads/issues/{id}:release','issues.release','wire/writes.go93-99'),
 ('heartbeat','POST /v0/beads/issues/{id}:heartbeat','issues.heartbeat','heartbeater.go67-80'),
 ('close','POST /v0/beads/issues/{id}:close or issues:batchClose','issues.close / issues.batchClose','wire/writes.go157-163,426-428'),
 ('reopen','POST /v0/beads/issues/{id}:reopen','issues.reopen','wire/writes.go171-177'),
 ('delete','POST /v0/beads/issues:delete','issues.delete','wire/writes.go393-398'),
 ('dep add','POST /v0/beads/dependencies:add','dependencies.add','wire/writes.go352-353'),
 ('dep remove','POST /v0/beads/dependencies:remove','dependencies.remove','wire/writes.go366-368'),
 ('dep list','GET /v0/beads/dependencies','dependencies.list','wire/paths.go89;wire/handshake.go88'),
 ('comments add','POST /v0/beads/issues/{id}/comments','issues.addComment','wire/writes.go117-123;wire/paths.go154-156'),
 ('comments list','GET /v0/beads/issues/{id}?include_comments=true','issues.get','detail_reads.go37-55,131-134'),
 ('label add/remove','PATCH /v0/beads/issues/{id} with add_labels/remove_labels','issues.update','cmd/bd/label.go64-73,171-178;lifecycle.go1054-1058;wire/writes.go286-300'),
 ('label list','GET /v0/beads/issues/{id}','issues.get','cmd/bd/label.go1059-1075;detail_reads.go74-83')]
conditional=[
 {'token':'issues.update.claim','when':'update --claim combined with a patch, guard, force override or AllowTemplate; bare --claim has claimIssue fallback. Explicitly named flag means architect should decide combined-form scope.','evidence':'lifecycle.go482-519'},
 {'token':'issues.list.noAssignee / issues.list.title / issues.list.ids / issues.list.filters','when':'Only requests carrying corresponding optional list/search filters; not required by a bare command.','evidence':'role_reader.go82-138;wire/handshake.go175-200'},
 {'token':'issues.delete.containmentCascade','when':'Only delete request Cascade=true (--cascade).','evidence':'deleter.go70-73,115-129'},
 {'token':'issues.create.gates / issues.update.gates','when':'Create/update requests carrying gate members.','evidence':'lifecycle.go73,402-405;wire/handshake.go350-360'},
 {'token':'issues.update.closedBySession','when':'Update patch ClosedBySession.Set.','evidence':'lifecycle.go407-409;wire/handshake.go363-371'},
 {'token':'issues.update.persistence','when':'Update changes persistence plane; promote/demote is not in required command list.','evidence':'lifecycle.go522-539;wire/handshake.go332-338'},
 {'token':'issues.batchClose.claimNext','when':'CloseBatch ClaimNext requested (--claim-next/--continue), not ready --claim.','evidence':'batchcloser.go453-472;wire/handshake.go392-402'},
 {'token':'issues.list.sort','when':'Optimization chooses server sorting; no unconditional refusal solely from missing token, client can sort.','evidence':'list_walk.go200-219'},
 {'token':'issues.batchGet','when':'Optional multi-get fast path; absent token falls back to one-at-time GET.','evidence':'batchgetter.go70-76'},
 {'token':'issues.create.defaultPriority','when':'Changes how omitted priority is encoded; absent token uses explicit legacy default rather than pre-dial refusal.','evidence':'lifecycle.go1230-1268'}]
x={'repository':str(checkout),'tag':'v1.4.2','commit':rev,'scope':'All required command names and explicitly named forms in1125: create--file,ready--claim,update--claim. Conditional advanced arguments separated; no claim of supporting every optional bd flag.','command_routes':[{'command':a,'route':b,'token':c,'evidence':d}for a,b,c,d in commands],'mandatory_additional_behavior_token':['issues.list.search'],'conditional_behavior_tokens':conditional,'false_lead_resolution':'CLI command names are not HTTP operation names. label edits usecachedissues.update; label/comments reads usecachedissues.get; search usescachedissues.list. Thus1107commandexecution does not require forwarding and no CLI503 conflict follows from these commands.','snippets':snippets}
(W/'bd-1.4.2-command-route-trace.json').write_text(json.dumps(x,indent=2)+'\n');print('Saved22requiredcommandrows and pinned snippets; extra unconditional token:issues.list.search; conditionaltokens separated')
