use std::{fmt, io};

use rusqlite::ErrorCode;

use crate::core::crypto;

#[derive(Debug)]
pub enum Error {
    Crypto(crypto::Error),
    Sqlite(rusqlite::Error),
    File(io::Error),
    WeakPassword,
    NotAVault,
    NewerFormat,
    ChangedOutside,
    Tampered,
    OtherVault,
    BadCopy,
    NeedsKeyFile,
    KeyFileUnavailable(io::Error),
    NotAKeyFile,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Crypto(e) => e.fmt(f),
            Error::Sqlite(e) => write!(f, "Falha no arquivo do cofre: {e}"),
            Error::File(e) => write!(f, "Não foi possível usar o arquivo: {e}"),
            Error::WeakPassword => f.write_str("Senha fraca. Veja na lista o que falta"),
            Error::NotAVault => f.write_str("Este arquivo não é um cofre do Keepo"),
            Error::NewerFormat => f.write_str("Este cofre foi criado por uma versão mais nova do Keepo"),
            Error::ChangedOutside => f.write_str("O arquivo mudou fora do Keepo. Abra o cofre de novo"),
            Error::Tampered => {
                f.write_str("Registros deste cofre foram apagados ou trocados fora do Keepo. Abra um backup")
            }
            Error::OtherVault => f.write_str("Este backup é de outro cofre"),
            Error::BadCopy => f.write_str("A cópia saiu diferente do cofre e foi descartada"),
            Error::NeedsKeyFile => f.write_str("Este cofre também pede o arquivo-chave. Escolha o arquivo"),
            Error::KeyFileUnavailable(e) => {
                write!(f, "Arquivo-chave indisponível. Conecte o pendrive ou escolha o arquivo: {e}")
            }
            Error::NotAKeyFile => f.write_str("Este arquivo não é um arquivo-chave do Keepo ou está danificado"),
        }
    }
}

impl std::error::Error for Error {}

impl From<crypto::Error> for Error {
    fn from(e: crypto::Error) -> Self {
        Error::Crypto(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase) => Error::NotAVault,
            _ => Error::Sqlite(e),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::File(e)
    }
}
