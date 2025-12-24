use std::io;

use crate::core::{InterpolationType, SceneParser};
use crate::itrace_api::ITraceAPI;
use crate::system::{Module, Parser, UI};

#[derive(Clone, Debug, Default)]
pub struct ShaveRibParser;

impl ShaveRibParser {
    pub fn parse_file(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        let mut parser = match Parser::new(filename) {
            Ok(p) => p,
            Err(err) => {
                UI::print_error(Module::USER, format!("RIB - File not found: {}", err));
                return false;
            }
        };

        if let Err(err) = parser.check_next_token("version") {
            UI::print_error(Module::USER, format!("RIB - Expected version token: {}", err));
            return false;
        }
        if let Err(err) = parser.check_next_token("3.04") {
            UI::print_error(Module::USER, format!("RIB - Unsupported version: {}", err));
            return false;
        }
        if let Err(err) = parser.check_next_token("TransformBegin") {
            UI::print_error(Module::USER, format!("RIB - Missing TransformBegin: {}", err));
            return false;
        }

        // Procedural block handling
        match parser.peek_next_token("Procedural") {
            Ok(true) => {
                if !self.parse_procedural(&mut parser, api) {
                    return false;
                }
                return true;
            }
            Ok(false) => {}
            Err(err) => {
                UI::print_error(Module::USER, format!("RIB - Error peeking token: {}", err));
                return false;
            }
        }

        let mut cubic = false;
        match parser.peek_next_token("Basis") {
            Ok(true) => {
                cubic = true;
                // u basis
                if let Err(err) = parser.check_next_token("catmull-rom") {
                    UI::print_error(Module::USER, format!("RIB - Invalid Basis: {}", err));
                    return false;
                }
                if let Err(err) = parser.check_next_token("1") {
                    UI::print_error(Module::USER, format!("RIB - Invalid Basis step: {}", err));
                    return false;
                }
                // v basis
                if let Err(err) = parser.check_next_token("catmull-rom") {
                    UI::print_error(Module::USER, format!("RIB - Invalid Basis: {}", err));
                    return false;
                }
                if let Err(err) = parser.check_next_token("1") {
                    UI::print_error(Module::USER, format!("RIB - Invalid Basis step: {}", err));
                    return false;
                }
            }
            Ok(false) => {}
            Err(err) => {
                UI::print_error(Module::USER, format!("RIB - Error peeking Basis: {}", err));
                return false;
            }
        }

        // Skip Declare statements
        loop {
            match parser.peek_next_token("Declare") {
                Ok(true) => {
                    let _ = self.next_token(&mut parser);
                    let _ = self.next_token(&mut parser);
                }
                Ok(false) => break,
                Err(err) => {
                    UI::print_error(Module::USER, format!("RIB - Error parsing Declare: {}", err));
                    return false;
                }
            }
        }

        let mut index = 0;
        if let Err(err) = parser.check_next_token("Curves") {
            UI::print_error(Module::USER, format!("RIB - Expected Curves: {}", err));
            return false;
        }

        let mut done = false;
        while !done {
            if cubic {
                if let Err(err) = parser.check_next_token("cubic") {
                    UI::print_error(Module::USER, format!("RIB - Expected cubic: {}", err));
                    return false;
                }
            } else if let Err(err) = parser.check_next_token("linear") {
                UI::print_error(Module::USER, format!("RIB - Expected linear: {}", err));
                return false;
            }

            let nverts = match self.parse_int_array(&mut parser) {
                Ok(v) => v,
                Err(err) => {
                    UI::print_error(Module::USER, format!("RIB - Failed to parse curve vertex counts: {}", err));
                    return false;
                }
            };
            if nverts.is_empty() {
                UI::print_error(Module::USER, "RIB - Empty curve vertex count array".to_string());
                return false;
            }
            for &v in &nverts[1..] {
                if v != nverts[0] {
                    UI::print_error(Module::USER, "RIB - Found variable number of hair segments".to_string());
                    return false;
                }
            }
            let nhairs = nverts.len();

            UI::print_info(Module::USER, format!("RIB - Parsed {} hair curves", nhairs));

            // segments parameter is per-curve minus 1
            api.clear_parameters(false);
            api.parameter_int("segments", nverts[0] - 1);

            if let Err(err) = parser.check_next_token("nonperiodic") {
                UI::print_error(Module::USER, format!("RIB - Expected nonperiodic: {}", err));
                return false;
            }

            if let Err(err) = parser.check_next_token("P") {
                UI::print_error(Module::USER, format!("RIB - Expected P block: {}", err));
                return false;
            }

            let points = match self.parse_float_array(&mut parser) {
                Ok(v) => v,
                Err(err) => {
                    UI::print_error(Module::USER, format!("RIB - Invalid point array: {}", err));
                    return false;
                }
            };

            if points.len() != 3 * nhairs * (nverts[0] as usize) {
                UI::print_error(Module::USER, format!("RIB - Invalid number of points - expecting {} - found {}", nhairs * nverts[0] as usize, points.len() / 3));
                return false;
            }
            api.parameter_points("points", InterpolationType::VERTEX, points);

            if let Err(err) = parser.check_next_token("width") {
                UI::print_error(Module::USER, format!("RIB - Expected width block: {}", err));
                return false;
            }
            let widths = match self.parse_float_array(&mut parser) {
                Ok(v) => v,
                Err(err) => {
                    UI::print_error(Module::USER, format!("RIB - Invalid width array: {}", err));
                    return false;
                }
            };
            if widths.len() != nhairs * (nverts[0] as usize) {
                UI::print_error(Module::USER, format!("RIB - Invalid number of hair widths - expecting {} - found {}", nhairs * nverts[0] as usize, widths.len()));
                return false;
            }
            api.parameter_floats("widths", InterpolationType::VERTEX, widths);

            let name = format!("{}[{}]", filename, index);
            UI::print_info(Module::USER, format!("RIB - Creating hair object \"{}\"", name));

            let geom_ok = api.create_geometry(&name, "hair");
            api.clear_parameters(true);
            if !geom_ok {
                UI::print_error(Module::USER, format!("RIB - Failed to create hair geometry for {}", name));
                return false;
            }

            api.clear_parameters(false);
            api.parameter_string("geometry", &name);
            let inst_ok = api.create_instance(&format!("{}.instance", name));
            api.clear_parameters(true);
            if !inst_ok {
                UI::print_error(Module::USER, format!("RIB - Failed to create hair instance for {}", name));
                return false;
            }

            UI::print_info(Module::USER, "RIB - Searching for next curve group ...".to_string());
            loop {
                match self.next_token(&mut parser) {
                    Ok(Some(tok)) => {
                        if tok == "TransformEnd" {
                            done = true;
                            break;
                        } else if tok == "Curves" {
                            break;
                        }
                    }
                    Ok(None) => {
                        done = true;
                        break;
                    }
                    Err(err) => {
                        UI::print_error(Module::USER, format!("RIB - Error scanning for next curve group: {}", err));
                        return false;
                    }
                }
            }
            index += 1;
        }

        UI::print_info(Module::USER, "RIB - Finished reading rib file".to_string());
        true
    }

    fn parse_procedural(&self, parser: &mut Parser, api: &mut ITraceAPI) -> bool {
        let mut done = false;
        while !done {
            if let Err(err) = parser.check_next_token("DelayedReadArchive") {
                UI::print_error(Module::USER, format!("RIB - Procedural parse error: {}", err));
                return false;
            }
            if let Err(err) = parser.check_next_token("[") {
                UI::print_error(Module::USER, format!("RIB - Procedural missing [ : {}", err));
                return false;
            }
            let file = match self.next_token(parser) {
                Ok(Some(f)) => f,
                Ok(None) => {
                    UI::print_error(Module::USER, "RIB - Unexpected EOF in procedural block".to_string());
                    return false;
                }
                Err(err) => {
                    UI::print_error(Module::USER, format!("RIB - Procedural token error: {}", err));
                    return false;
                }
            };
            UI::print_info(Module::USER, format!("RIB - Reading voxel: \"{}\" ...", &file));
            api.include(&file);
            if let Err(err) = parser.check_next_token("]") {
                UI::print_error(Module::USER, format!("RIB - Procedural missing ] : {}", err));
                return false;
            }

            // Advance until next Procedural or TransformEnd
            loop {
                match self.next_token(parser) {
                    Ok(Some(tok)) => {
                        if tok == "TransformEnd" {
                            done = true;
                            break;
                        } else if tok == "Procedural" {
                            break;
                        }
                    }
                    Ok(None) => {
                        done = true;
                        break;
                    }
                    Err(err) => {
                        UI::print_error(Module::USER, format!("RIB - Procedural scan error: {}", err));
                        return false;
                    }
                }
            }
        }
        true
    }

    fn parse_int_array(&self, parser: &mut Parser) -> Result<Vec<i32>, io::Error> {
        let mut values = Vec::new();
        let mut done = false;
        while !done {
            let tok = self.next_token(parser)?.ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Unexpected EOF parsing int array"))?;
            let mut token = tok;
            if token.starts_with('[') {
                token = token[1..].to_string();
            }
            if token.ends_with(']') {
                token = token.trim_end_matches(']').to_string();
                done = true;
            }
            if token.is_empty() {
                continue;
            }
            match token.parse::<i32>() {
                Ok(v) => values.push(v),
                Err(err) => return Err(io::Error::new(io::ErrorKind::InvalidData, err)),
            }
        }
        Ok(values)
    }

    fn parse_float_array(&self, parser: &mut Parser) -> Result<Vec<f32>, io::Error> {
        let mut values = Vec::new();
        let mut done = false;
        while !done {
            let tok = self.next_token(parser)?.ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Unexpected EOF parsing float array"))?;
            let mut token = tok;
            if token.starts_with('[') {
                token = token[1..].to_string();
            }
            if token.ends_with(']') {
                token = token.trim_end_matches(']').to_string();
                done = true;
            }
            if token.is_empty() {
                continue;
            }
            match token.parse::<f32>() {
                Ok(v) => values.push(v),
                Err(err) => return Err(io::Error::new(io::ErrorKind::InvalidData, err)),
            }
        }
        Ok(values)
    }

    fn next_token(&self, parser: &mut Parser) -> Result<Option<String>, io::Error> {
        parser.get_next_token()
    }
}

impl SceneParser for ShaveRibParser {
    fn parse(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        self.parse_file(filename, api)
    }
}
