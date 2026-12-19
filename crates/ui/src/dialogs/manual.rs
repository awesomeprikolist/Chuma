//! Typed editor for common client profiles. The engine validates the generated
//! outbound through the same path as an imported JSON object.
use super::*;
use serde_json::json;

impl App {
    pub(super) fn manual_json(&self) -> Result<String, String> {
        let lang = self.lang();
        let f = &self.form;
        let port = f
            .port
            .parse::<u16>()
            .ok()
            .filter(|v| *v != 0)
            .ok_or(lang.invalid_port())?;
        if f.hostname.trim().is_empty() {
            return Err(lang.enter_address().into());
        }
        let mut v = json!({"type":f.method,"server":f.hostname.trim(),"server_port":port,"tag":f.name.trim()});
        match f.method.as_str() {
            "socks" | "http" | "trusttunnel" | "naive" | "mieru" | "ikev2-client" => {
                if !f.user.is_empty() {
                    v["username"] = json!(f.user)
                }
                if !f.credential.is_empty() {
                    v["password"] = json!(f.credential)
                }
            }
            "vless" | "vmess" | "tuic" => {
                v["uuid"] = json!(f.user.trim());
                if f.method == "vmess" {
                    v["security"] = json!("auto")
                }
                if f.method == "tuic" {
                    v["password"] = json!(f.credential)
                }
            }
            "snell" => {
                v["version"] = json!(4);
                v["psk"] = json!(f.credential);
            }
            "ssh" => {
                v["user"] = json!(f.user);
                v["password"] = json!(f.credential)
            }
            "shadowsocks" => {
                v["method"] = json!(f.user);
                v["password"] = json!(f.credential)
            }
            _ => v["password"] = json!(f.credential),
        }
        if f.method == "mieru" {
            v["transport"] = json!(if f.transport == "udp" { "UDP" } else { "TCP" });
        }
        if matches!(f.method.as_str(), "vless" | "vmess" | "trojan") {
            let path = f.endpoint_path.trim();
            let host = f.host_header.trim();
            match f.transport.as_str() {
                "ws" | "httpupgrade" | "http" => {
                    let mut net =
                        json!({"type":f.transport,"path":if path.is_empty(){"/"}else{path}});
                    if !host.is_empty() {
                        match f.transport.as_str() {
                            "ws" => net["headers"] = json!({"Host":host}),
                            "http" => net["host"] = json!([host]),
                            _ => net["host"] = json!(host),
                        }
                    }
                    v["transport"] = net
                }
                "grpc" => {
                    v["transport"] =
                        json!({"type":"grpc","service_name":path.trim_start_matches('/')})
                }
                _ => (),
            }
        }
        if f.tls && has_tls(&f.method) {
            v["tls"] = json!({"enabled":true});
            if !f.sni.is_empty() {
                v["tls"]["server_name"] = json!(f.sni.trim())
            }
        }
        if f.reality && f.method == "vless" && f.tls {
            let sid = f.short_id.trim();
            if sid.len() > 16
                || !sid.len().is_multiple_of(2)
                || !sid.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(lang.short_id_hint().into());
            }
            v["tls"]["utls"] = json!({"enabled":true,"fingerprint":"chrome"});
            v["tls"]["reality"] =
                json!({"enabled":true,"public_key":f.public_key.trim(),"short_id":sid});
        }
        if f.vision && f.method == "vless" && f.tls && matches!(f.transport.as_str(), "" | "tcp") {
            v["flow"] = json!("xtls-rprx-vision");
        }
        Ok(v.to_string())
    }
    pub(super) fn manual(&self, ctx: &Ctx) -> Html {
        let lang = self.lang();
        let f = &self.form;
        let method = f.method.as_str();
        let uuid = matches!(method, "vless" | "vmess" | "tuic");
        let creds = matches!(
            method,
            "socks"
                | "http"
                | "ssh"
                | "shadowsocks"
                | "naive"
                | "mieru"
                | "trusttunnel"
                | "ikev2-client"
        );
        let v2 = matches!(method, "vless" | "vmess" | "trojan");
        let tcp = matches!(f.transport.as_str(), "" | "tcp");
        let required = matches!(
            method,
            "hysteria2" | "tuic" | "anytls" | "naive" | "trusttunnel"
        );
        let transport_change = ctx.link().callback(|event| {
            edit(move |a| {
                let f = &mut a.form;
                f.transport = value(event);
                f.endpoint_path.clear();
                f.host_header.clear();
                if f.transport != "tcp" {
                    f.vision = false
                }
            })
        });
        let security_change = ctx.link().callback(|event| {
            edit(move |a| {
                let f = &mut a.form;
                let mode = value(event);
                f.reality = mode == "reality";
                f.tls = mode != "none";
                if !f.tls {
                    f.vision = false
                }
                if !f.reality {
                    f.public_key.clear();
                    f.short_id.clear()
                }
            })
        });
        let onchange = ctx.link().callback(|event| {
            edit(move |a| {
                let f = &mut a.form;
                f.method = value(event);
                f.user.clear();
                f.credential.clear();
                f.sni.clear();
                f.transport.clear();
                f.endpoint_path.clear();
                f.host_header.clear();
                f.vision = false;
                f.reality = false;
                f.public_key.clear();
                f.short_id.clear();
                f.tls = has_tls(&f.method) && f.method != "http";
                f.port = match f.method.as_str() {
                    "ssh" => "22",
                    "ikev2-client" => "500",
                    "socks" => "1080",
                    "shadowsocks" => "8388",
                    "http" => "8080",
                    _ => "443",
                }
                .into();
            })
        });
        html! {<>
            <div class="two-col">
                <label class="field"><span>{lang.protocol()}</span><select class="input" aria-label={lang.protocol()} {onchange}>
                    {for [("vless","VLESS"),("vmess","VMess"),("trojan","Trojan"),("shadowsocks","Shadowsocks"),("hysteria2","Hysteria2"),("tuic","TUIC"),("anytls","AnyTLS"),("socks","SOCKS5"),("http","HTTP(S)"),("ssh","SSH"),("naive","Naïve"),("trusttunnel","TrustTunnel"),("mieru","Mieru"),("ikev2-client","IKEv2"),("snell","Snell 4")].into_iter().map(|(key,label)|html!{
                        <option value={key} selected={key==method}>{label}</option>
                    })}
                </select></label>
                {self.input_name(ctx,lang.server_name())}
            </div>
            <div class="host-port">
                <label class="field"><span>{lang.server()}</span><input type="text" class="input" placeholder="vpn.example.org" required=true value={f.hostname.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.hostname=int_value(e)))}/></label>
                <label class="field"><span>{lang.port()}</span><input type="number" class="input" min="1" max="65535" required=true value={f.port.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.port=int_value(e)))}/></label>
            </div>
            if creds||uuid{
                <label class="field"><span>{if uuid{"UUID"}else if method=="shadowsocks"{lang.cipher()}else{lang.username()}}</span>
                    <input type="text" class="input" autocomplete="off" placeholder={if method=="shadowsocks"{"aes-256-gcm"}else{""}} required={uuid||!matches!(method,"socks"|"http")} value={f.user.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.user=int_value(e)))}/>
                </label>
            }
            if !matches!(method,"vmess"|"vless"){
                <label class="field"><span>{if method=="snell"{lang.shared_key()}else{lang.password()}}</span>
                    <div class="input-icon"><input type={if f.show{"text"}else{"password"}} autocomplete="new-password" required={!matches!(method,"socks"|"http")} value={f.credential.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.credential=int_value(e)))}/>{self.eye(ctx)}</div>
                </label>
            }
            if has_tls(method)||v2||method=="mieru"{
                <div class={if v2{"two-col"}else{"stack"}}>
                    if v2||method=="mieru"{
                        <label class="field"><span>{lang.transport()}</span>
                            <select class="input" aria-label={lang.transport()} onchange={transport_change}>
                                <option value="tcp" selected={tcp}>{"TCP"}</option>
                                if method=="mieru"{<option value="udp" selected={f.transport=="udp"}>{"UDP"}</option>}
                                else{
                                    {for [("ws","WebSocket"),("grpc","gRPC"),("http","HTTP / 2"),("httpupgrade","HTTPUpgrade")].into_iter().map(|(key,title)|html!{
                                        <option value={key} selected={f.transport==key}>{title}</option>
                                    })}
                                }
                            </select>
                        </label>
                    }
                    if has_tls(method){
                        <label class="field"><span>{lang.security()}</span>
                            <select class="input" aria-label={lang.security()} onchange={security_change} disabled={required}>
                                <option value="tls" selected={f.tls&&!f.reality}>{"TLS"}</option>
                                if method=="vless"{<option value="reality" selected={f.reality}>{"REALITY"}</option>}
                                if !required{<option value="none" selected={!f.tls}>{lang.no_tls()}</option>}
                            </select>
                        </label>
                    }
                </div>
            }
            if v2 && !tcp{
                <div class={if f.transport=="grpc"{"stack"}else{"two-col"}}>
                    <label class="field"><span>{if f.transport=="grpc"{lang.grpc_service()}else{lang.path()}}</span>
                        <input class="input" type="text" spellcheck="false" placeholder={if f.transport=="grpc"{"serviceName"}else{"/"}}
                            value={f.endpoint_path.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.endpoint_path=int_value(e)))}/>
                    </label>
                    if f.transport!="grpc"{
                        <label class="field"><span>{lang.host_header()}</span>
                            <input class="input" type="text" spellcheck="false" placeholder={lang.optional()}
                                value={f.host_header.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.host_header=int_value(e)))}/>
                        </label>
                    }
                </div>
            }
            if f.tls && has_tls(method){
                <div class={if f.reality{"two-col"}else{"stack"}}>
                    <label class="field"><span>{lang.tls_sni()}</span>
                        <input class="input" type="text" spellcheck="false" required={f.reality} placeholder={if f.reality{"example.org"}else{lang.use_server_address()}}
                            value={f.sni.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.sni=int_value(e)))}/>
                    </label>
                    if f.reality{
                        <label class="field"><span>{"Short ID"}</span>
                            <input class="input" type="text" spellcheck="false" maxlength="16" placeholder={lang.optional()}
                                value={f.short_id.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.short_id=int_value(e)))}/>
                        </label>
                    }
                </div>
                if f.reality{
                    <label class="field"><span>{lang.reality_key()}</span>
                        <input class="input" type="text" spellcheck="false" required=true placeholder="pbk"
                            value={f.public_key.clone()} oninput={ctx.link().callback(|e|edit(move|a|a.form.public_key=int_value(e)))}/>
                    </label>
                }
                if method=="vless" && tcp{
                    <div class="between">
                        <span>{"XTLS Vision"}</span>
                        {switch(f.vision,"XTLS Vision",click(ctx,|a|a.form.vision = !a.form.vision),false)}
                    </div>
                }
            }
        </>}
    }
}

fn has_tls(method: &str) -> bool {
    !matches!(
        method,
        "socks" | "ssh" | "shadowsocks" | "snell" | "ikev2-client" | "mieru"
    )
}
