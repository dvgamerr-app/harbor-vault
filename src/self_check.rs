use crate::{
    agent, passkey,
    vault::{self, Item, Kind},
};
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeCheck {
    Skip,
    Native,
}

pub fn run(pipe: PipeCheck) -> Result<()> {
    anyhow::ensure!(
        pipe == PipeCheck::Skip || cfg!(windows),
        "Native pipe diagnostic is currently available on Windows only"
    );
    crate::server::self_check()?;
    let mut v = vault::create("correct horse battery staple")?;
    let mut login = Item::new(Kind::Login);
    login.name = "Example".into();
    login.secret = "private sentinel value".into();
    v.data.items.push(login);
    let check_dir = std::env::temp_dir()
        .join("harbor-vault-checks")
        .join(format!("vault-{}", std::process::id()));
    std::fs::create_dir_all(check_dir.parent().expect("Check parent"))
        .context("Create check parent")?;
    std::fs::create_dir(&check_dir)
        .with_context(|| format!("Create check directory {}", check_dir.display()))?;
    let check_path = check_dir.join("roundtrip.vault");
    vault::save(&check_path, &v).context("Persist encrypted check vault")?;
    v.data.items[0].name = "Edited".into();
    vault::save(&check_path, &v)?;
    assert_eq!(
        vault::load(&check_path, "correct horse battery staple")?
            .data
            .items[0]
            .name,
        "Edited"
    );
    std::fs::remove_file(&check_path).context("Remove check vault")?;
    std::fs::remove_dir(&check_dir).context("Remove check directory")?;
    let bytes = vault::encode(&v)?;
    assert!(!String::from_utf8_lossy(&bytes).contains("private sentinel value"));
    assert_eq!(
        vault::decode(&bytes, "correct horse battery staple")?
            .data
            .items[0]
            .secret,
        "private sentinel value"
    );
    assert!(vault::decode(&bytes, "incorrect password").is_err());
    let mut changed: serde_json::Value = serde_json::from_slice(&bytes)?;
    let mut cipher =
        STANDARD.decode(changed["ciphertext"].as_str().expect("Ciphertext is text"))?;
    cipher[0] ^= 1;
    changed["ciphertext"] = STANDARD.encode(cipher).into();
    assert!(
        vault::decode(
            &serde_json::to_vec(&changed)?,
            "correct horse battery staple"
        )
        .is_err()
    );

    let mut question = passkey::Question {
        operation: passkey::Operation::Create,
        site: "example.test".into(),
        site_name: String::new(),
        user: b"user".to_vec(),
        account: "user".into(),
        display_name: String::new(),
        client_hash: [1; 32],
        credentials: vec![],
    };
    let (mut credential, attestation) = passkey::create(&question)?;
    let _: ciborium::value::Value = ciborium::from_reader(attestation.as_slice())?;
    question.credentials = vec![STANDARD.decode(&credential.credential_id)?];
    let answer = passkey::sign(&mut credential, &question)?;
    let _: ciborium::value::Value = ciborium::from_reader(answer.as_slice())?;
    assert_eq!(credential.counter, 0);
    credential.counter = 41;
    passkey::sign(&mut credential, &question)?;
    assert_eq!(credential.counter, 42);
    question.site = "evil.test".into();
    assert!(passkey::sign(&mut credential, &question).is_err());

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut item = Item::new(Kind::Ssh);
        item.name = "test key".into();
        item.secret = agent::generate();
        let blob = agent::public_blob(&item.secret)?;
        let mut data = crate::vault::Contents::default();
        data.items.push(item);
        let shared = Arc::new(Mutex::new(agent::State {
            data: Some(data),
            enabled: true,
            generation: 1,
            ..Default::default()
        }));
        let (tx, mut rx) = tokio::sync::mpsc::channel(2);
        let listed = agent::handle(&[11], &shared, &tx).await?;
        assert_eq!(listed[0], 12);
        assert_eq!(&listed[1..5], &1u32.to_be_bytes());
        let message = b"session authentication proof";
        let mut request = vec![13];
        agent::put_string(&mut request, &blob);
        agent::put_string(&mut request, message);
        request.extend_from_slice(&[0; 4]);
        let s = shared.clone();
        let t = tx.clone();
        let req = request.clone();
        let task = tokio::spawn(async move { agent::handle(&req, &s, &t).await });
        let approval = rx.recv().await.expect("A signing approval is requested");
        approval
            .reply
            .send(true)
            .expect("Approval receiver is alive");
        let signed = task.await??;
        assert_eq!(signed[0], 14);
        let mut r = &signed[1..];
        let mut sig = agent::read_string(&mut r).expect("Signature wrapper");
        assert_eq!(
            agent::read_string(&mut sig),
            Some(b"ssh-ed25519".as_slice())
        );
        let signature = agent::read_string(&mut sig).expect("Signature bytes");
        let mut public = blob.as_slice();
        agent::read_string(&mut public);
        let public = agent::read_string(&mut public).expect("Ed25519 public bytes");
        UnparsedPublicKey::new(&ED25519, public)
            .verify(message, signature)
            .expect("Agent signature verifies");

        let s = shared.clone();
        let t = tx.clone();
        let req = request.clone();
        let task = tokio::spawn(async move { agent::handle(&req, &s, &t).await });
        let approval = rx.recv().await.expect("Second approval");
        {
            let mut state = shared.lock().expect("Shared state");
            state.generation += 1;
            state.data = None;
        }
        approval.reply.send(true).expect("Approval receiver alive");
        assert!(
            task.await?.is_err(),
            "Lock while approval is pending must reject signing"
        );
        assert_eq!(
            agent::handle(&[11], &shared, &tx).await?,
            vec![12, 0, 0, 0, 0]
        );
        for malformed in [
            vec![],
            vec![13],
            vec![13, 255, 255, 255, 255],
            vec![17],
            vec![11, 0],
        ] {
            assert!(agent::handle(&malformed, &shared, &tx).await.is_err());
        }
        let host_secret = agent::generate();
        let host_key = agent::key(&host_secret)?;
        let host_blob = agent::public_blob(&host_secret)?;
        let session = [42u8; 32];
        let mut host_sig = vec![];
        agent::put_string(&mut host_sig, b"ssh-ed25519");
        agent::put_string(&mut host_sig, host_key.sign(&session).as_ref());
        let mut bind = vec![];
        agent::put_string(&mut bind, b"session-bind@openssh.com");
        agent::put_string(&mut bind, &host_blob);
        agent::put_string(&mut bind, &session);
        agent::put_string(&mut bind, &host_sig);
        bind.push(0);
        let verified = crate::session::verify(&bind)?;
        assert_eq!(verified.session, session);
        assert!(!verified.forwarded);
        let mut forwarded = bind.clone();
        *forwarded.last_mut().expect("Forwarding byte") = 2;
        assert!(crate::session::verify(&forwarded)?.forwarded);
        let mut tampered = bind.clone();
        let n = tampered.len();
        tampered[n - 2] ^= 1;
        assert!(crate::session::verify(&tampered).is_err());
        println!("PASS: encrypted persistence, wrong password/tampering, passkey ES256/RP/exclusion/counters, SSH approval/signature/lock race, host binding/forwarding detection");
        {
            use tokio::io::{AsyncReadExt,AsyncWriteExt};
            let (mut client,server)=tokio::io::duplex(8192);
            let state=shared.clone();let approver=tx.clone();
            let transport=tokio::spawn(async move {agent::connection(server,None,state,approver).await});
            client.write_u32(1).await?;client.write_all(&[11]).await?;
            assert_eq!(client.read_u32().await?,5);let mut response=[0;5];client.read_exact(&mut response).await?;assert_eq!(response,[12,0,0,0,0]);
            let mut packet=vec![27];packet.extend_from_slice(&bind);client.write_u32(packet.len() as u32).await?;client.write_all(&packet).await?;
            assert_eq!(client.read_u32().await?,1);assert_eq!(client.read_u8().await?,6);
            drop(client);transport.await??;
        }
        println!("PASS: framed SSH stream and session-binding exchange");
        #[cfg(windows)]
        if pipe==PipeCheck::Native {
            use tokio::{
                io::{AsyncReadExt, AsyncWriteExt},
                net::windows::named_pipe::{ClientOptions, ServerOptions},
            };
            let endpoint = format!(r"\\.\pipe\harbor-self-check-{}", std::process::id());
            let server = ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .create(&endpoint).context("Create diagnostic Windows named pipe")?;
            let mut client = ClientOptions::new().open(&endpoint).context("Connect diagnostic Windows named pipe")?;
            server.connect().await?;
            let state = shared.clone();
            let approver = tx.clone();
            let transport =
                tokio::spawn(async move { agent::connection(server, None, state, approver).await });
            client.write_u32(1).await?;
            client.write_all(&[11]).await?;
            assert_eq!(client.read_u32().await?, 5);
            let mut listed = [0u8; 5];
            client.read_exact(&mut listed).await?;
            assert_eq!(listed, [12, 0, 0, 0, 0]);
            let mut packet = vec![27];
            packet.extend_from_slice(&bind);
            client.write_u32(packet.len() as u32).await?;
            client.write_all(&packet).await?;
            assert_eq!(client.read_u32().await?, 1);
            assert_eq!(client.read_u8().await?, 6);
            drop(client);
            transport.await??;
            println!("PASS: Windows named-pipe transport");
        }
        if pipe==PipeCheck::Skip {println!("NOT RUN: OS pipe/socket integration; use --self-test --self-test-pipe on Windows");}
        Ok::<_, anyhow::Error>(())
    })?;
    println!(
        "PASS: encrypted vault round-trip, wrong password, tamper rejection, passkey exclusion/RP/counter/signature, SSH list/sign/approval, lock race and malformed requests"
    );
    Ok(())
}
