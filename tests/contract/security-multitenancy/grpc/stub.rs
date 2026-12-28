//! A worker service that answers every call at once: what the transport tests exercise is who gets
//! to talk to it and for how long, not what it says.

use sagat_api_grpc::pb::worker_service_server::WorkerService;
use sagat_api_grpc::pb::{
    CompleteStepRequest, FailStepRequest, HeartbeatRequest, HeartbeatResponse, PollTasksRequest,
    PollTasksResponse, RegisterWorkerRequest, RegisterWorkerResponse, ResolveSecretsRequest,
    ResolveSecretsResponse, StepCommandResponse,
};
use tonic::{Request, Response, Status};

use sagat_api_grpc::AdmissionProvider;

pub struct Stub;

impl AdmissionProvider for Stub {}

#[tonic::async_trait]
impl WorkerService for Stub {
    type StreamTasksStream = tokio_stream::Empty<Result<PollTasksResponse, Status>>;

    async fn write_blob(
        &self,
        _: Request<tonic::Streaming<sagat_api_grpc::pb::WriteBlobRequest>>,
    ) -> Result<Response<sagat_api_grpc::pb::WriteBlobResponse>, Status> {
        Ok(Response::new(
            sagat_api_grpc::pb::WriteBlobResponse::default(),
        ))
    }
    type ReadBlobStream = tokio_stream::Empty<Result<sagat_api_grpc::pb::ReadBlobResponse, Status>>;
    async fn read_blob(
        &self,
        _: Request<sagat_api_grpc::pb::ReadBlobRequest>,
    ) -> Result<Response<Self::ReadBlobStream>, Status> {
        Ok(Response::new(tokio_stream::empty()))
    }

    async fn register_worker(
        &self,
        _: Request<RegisterWorkerRequest>,
    ) -> Result<Response<RegisterWorkerResponse>, Status> {
        Ok(Response::new(RegisterWorkerResponse::default()))
    }
    async fn poll_tasks(
        &self,
        _: Request<PollTasksRequest>,
    ) -> Result<Response<PollTasksResponse>, Status> {
        Ok(Response::new(PollTasksResponse::default()))
    }
    async fn stream_tasks(
        &self,
        _: Request<PollTasksRequest>,
    ) -> Result<Response<Self::StreamTasksStream>, Status> {
        Err(Status::unimplemented(
            "the transport fixture has no task source",
        ))
    }
    async fn heartbeat(
        &self,
        _: Request<HeartbeatRequest>,
    ) -> Result<Response<HeartbeatResponse>, Status> {
        Ok(Response::new(HeartbeatResponse::default()))
    }
    async fn complete_step(
        &self,
        _: Request<CompleteStepRequest>,
    ) -> Result<Response<StepCommandResponse>, Status> {
        Ok(Response::new(StepCommandResponse::default()))
    }
    async fn fail_step(
        &self,
        _: Request<FailStepRequest>,
    ) -> Result<Response<StepCommandResponse>, Status> {
        Ok(Response::new(StepCommandResponse::default()))
    }
    async fn append_step_logs(
        &self,
        _: Request<sagat_api_grpc::pb::AppendStepLogsRequest>,
    ) -> Result<Response<sagat_api_grpc::pb::AppendStepLogsResponse>, Status> {
        Err(Status::unimplemented("AppendStepLogs"))
    }
    async fn resolve_model_call(
        &self,
        _: Request<ResolveSecretsRequest>,
    ) -> Result<Response<sagat_api_grpc::pb::ResolvedModelCall>, Status> {
        Err(Status::unimplemented("agent resolution is not enabled"))
    }

    async fn resolve_mcp_call(
        &self,
        _: Request<ResolveSecretsRequest>,
    ) -> Result<Response<sagat_api_grpc::pb::ResolvedMcpCall>, Status> {
        Err(Status::unimplemented("agent resolution is not enabled"))
    }

    async fn resolve_database(
        &self,
        _: Request<ResolveSecretsRequest>,
    ) -> Result<Response<sagat_api_grpc::pb::ResolvedDatabase>, Status> {
        Ok(Response::new(
            sagat_api_grpc::pb::ResolvedDatabase::default(),
        ))
    }
    async fn resolve_secrets(
        &self,
        _: Request<ResolveSecretsRequest>,
    ) -> Result<Response<ResolveSecretsResponse>, Status> {
        Ok(Response::new(ResolveSecretsResponse::default()))
    }
}
